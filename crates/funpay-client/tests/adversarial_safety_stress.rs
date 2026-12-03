use funpay_client::safety::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Barrier;

#[tokio::test]
async fn test_high_concurrency_rate_limiter_100_tasks() {
    let limiter = Arc::new(TokenBucketRateLimiter::new());
    let account = "concurrency_test_seller";

    // --- Scenario A: 100 concurrent tasks hammering try_acquire for same account & action ---
    let barrier = Arc::new(Barrier::new(100));
    let mut handles = Vec::new();

    let success_count = Arc::new(AtomicUsize::new(0));
    let wait_count = Arc::new(AtomicUsize::new(0));

    for _ in 0..100 {
        let lim = limiter.clone();
        let bar = barrier.clone();
        let succ = success_count.clone();
        let wait = wait_count.clone();

        handles.push(tokio::spawn(async move {
            bar.wait().await;
            match lim.try_acquire(account, ActionType::ChatMessage).await {
                Ok(()) => {
                    succ.fetch_add(1, Ordering::SeqCst);
                }
                Err(wait_dur) => {
                    assert!(wait_dur > Duration::ZERO, "Wait duration must be positive");
                    assert!(
                        wait_dur <= Duration::from_millis(2000),
                        "Wait duration should not exceed min_interval (2000ms), got {:?}",
                        wait_dur
                    );
                    wait.fetch_add(1, Ordering::SeqCst);
                }
            }
        }));
    }

    for h in handles {
        h.await.expect("Task failed");
    }

    let total_succ = success_count.load(Ordering::SeqCst);
    let total_wait = wait_count.load(Ordering::SeqCst);

    println!(
        "[Stress Test] 100 concurrent tasks on 1 account: successes={}, rejected_with_wait={}",
        total_succ, total_wait
    );

    // Because min_interval is 2000ms, strictly EXACTLY 1 task can acquire at instant T0!
    assert_eq!(
        total_succ, 1,
        "Strict rate enforcement violated: exactly 1 request may succeed at instant T0"
    );
    assert_eq!(total_wait, 99, "Remaining 99 tasks must be rejected with wait time");

    // Verify token counts post-hammering
    let (global_tokens, account_tokens) = limiter
        .get_available_tokens(account, ActionType::ChatMessage)
        .await;
    println!(
        "[Stress Test] Tokens remaining: global={:.2}, account={:.2}",
        global_tokens, account_tokens
    );
    assert!(
        account_tokens >= 0.99 && account_tokens <= 1.05,
        "Account tokens must be ~1.0, got {}",
        account_tokens
    );
    assert!(
        global_tokens >= 8.99 && global_tokens <= 9.05,
        "Global tokens must be ~9.0, got {}",
        global_tokens
    );

    // --- Scenario B: 100 concurrent tasks across 100 DIFFERENT accounts on a FRESH limiter ---
    let limiter_multi = Arc::new(TokenBucketRateLimiter::new());
    let barrier_multi = Arc::new(Barrier::new(100));
    let succ_multi = Arc::new(AtomicUsize::new(0));
    let wait_multi = Arc::new(AtomicUsize::new(0));
    let mut handles_multi = Vec::new();

    for i in 0..100 {
        let lim = limiter_multi.clone();
        let bar = barrier_multi.clone();
        let succ = succ_multi.clone();
        let wait = wait_multi.clone();
        let acc_name = format!("multi_account_{}", i);

        handles_multi.push(tokio::spawn(async move {
            bar.wait().await;
            match lim.try_acquire(&acc_name, ActionType::GeneralHttp).await {
                Ok(()) => {
                    succ.fetch_add(1, Ordering::SeqCst);
                }
                Err(wait_dur) => {
                    assert!(wait_dur > Duration::ZERO);
                    wait.fetch_add(1, Ordering::SeqCst);
                }
            }
        }));
    }

    for h in handles_multi {
        h.await.expect("Multi-account task failed");
    }

    let total_succ_m = succ_multi.load(Ordering::SeqCst);
    let total_wait_m = wait_multi.load(Ordering::SeqCst);

    println!(
        "[Stress Test] 100 concurrent tasks across 100 accounts (fresh limiter): successes={}, rejected_with_wait={}",
        total_succ_m, total_wait_m
    );

    assert_eq!(
        total_succ_m, 1,
        "Global bucket min_interval must enforce max 1 request at instant T0 across all accounts"
    );
    assert_eq!(total_wait_m, 99);
}

#[tokio::test]
async fn test_rate_limiter_last_request_rollback_vulnerability() {
    let limiter = TokenBucketRateLimiter::new();

    // Account 1 succeeds with ChatMessage
    assert!(limiter.try_acquire("acc1", ActionType::ChatMessage).await.is_ok());

    // Account 2 attempts immediately (< 200ms) with GeneralHttp
    // Global returns Err(wait) because global min_interval (200ms) is active
    let res = limiter.try_acquire("acc2", ActionType::GeneralHttp).await;
    assert!(res.is_err());
    println!("[Observation] acc2 initial attempt rejected by global: {:?}", res);

    // Tokens were refunded
    let (_, acc2_tokens) = limiter.get_available_tokens("acc2", ActionType::GeneralHttp).await;
    assert!(acc2_tokens >= 3.99, "Token was refunded");

    // Wait 210ms so global is ready
    tokio::time::sleep(Duration::from_millis(210)).await;

    // Check acc2 again
    let res2 = limiter.try_acquire("acc2", ActionType::GeneralHttp).await;
    assert!(
        res2.is_ok(),
        "acc2 must succeed without phantom penalty after global cooldown because last_request was rolled back: {:?}",
        res2
    );
    println!("[Rate Limiter] acc2 succeeded without phantom penalty");
}

#[tokio::test]
async fn test_adversarial_anti_loop_attacks() {
    let suppressor = AntiLoopSuppressor::new(60, 2, 3);
    let chat_id = "victim_chat_101";

    // --- Attack 1: Rapid submission of identical messages ---
    let base_msg = "Hello buyer, thank you for your payment!";
    assert!(suppressor.check_outgoing(chat_id, base_msg).await.is_ok());
    suppressor.record_outgoing(chat_id, base_msg).await;

    assert!(suppressor.check_outgoing(chat_id, base_msg).await.is_ok());
    suppressor.record_outgoing(chat_id, base_msg).await;

    // 3rd to 50th attempts MUST all be 100% rejected
    for attempt in 3..=50 {
        let check = suppressor.check_outgoing(chat_id, base_msg).await;
        assert!(
            matches!(check, Err(SafetyError::DuplicateMessageSuppressed { .. })),
            "Attempt {} of identical message must be rejected as duplicate",
            attempt
        );
    }

    // --- Attack 2: Adversarial evasion with casing, punctuation, whitespace & emojis ---
    let mutations = vec![
        "HELLO BUYER, THANK YOU FOR YOUR PAYMENT!",
        "  h e l l o   b u y e r ,   t h a n k   y o u   f o r   y o u r   p a y m e n t ! ! ! ",
        "Hello buyer, thank you for your payment! 😊🎉🚀",
        "Hello! Buyer? Thank: you; for. your, payment...",
        "HELLO buyer, THANK you FOR your PAYMENT???",
    ];

    for (idx, mut_text) in mutations.iter().enumerate() {
        let check = suppressor.check_outgoing(chat_id, mut_text).await;
        assert!(
            matches!(check, Err(SafetyError::DuplicateMessageSuppressed { .. })),
            "Mutation #{} '{}' bypassed normalization deduplication!",
            idx,
            mut_text
        );
    }

    // --- Attack 3: Cyrillic mutation evasion ---
    let cyrillic_chat = "cyrillic_chat_202";
    let ru_msg1 = "Ваш товар успешно передан! Приятной игры.";
    assert!(suppressor.check_outgoing(cyrillic_chat, ru_msg1).await.is_ok());
    suppressor.record_outgoing(cyrillic_chat, ru_msg1).await;

    assert!(suppressor.check_outgoing(cyrillic_chat, ru_msg1).await.is_ok());
    suppressor.record_outgoing(cyrillic_chat, ru_msg1).await;

    let ru_mutations = vec![
        "ВАШ ТОВАР УСПЕШНО ПЕРЕДАН! ПРИЯТНОЙ ИГРЫ.",
        "ваш товар успешно передан... приятной игры???",
        "  В а ш   т о в а р   у с п е ш н о   п е р е д а н !   п р и я т н о й   и г р ы ! ",
        "Ваш товар успешно передан! Приятной игры. 👍🔥",
    ];

    for (idx, ru_mut) in ru_mutations.iter().enumerate() {
        let check = suppressor.check_outgoing(cyrillic_chat, ru_mut).await;
        assert!(
            matches!(check, Err(SafetyError::DuplicateMessageSuppressed { .. })),
            "Cyrillic mutation #{} '{}' bypassed normalization deduplication!",
            idx,
            ru_mut
        );
    }

    // --- Attack 4: Consecutive bot turns exceeding limit (without buyer response) ---
    let turns_chat = "consecutive_turns_chat";
    assert!(suppressor.check_outgoing(turns_chat, "Turn 1").await.is_ok());
    suppressor.record_outgoing(turns_chat, "Turn 1").await;

    assert!(suppressor.check_outgoing(turns_chat, "Turn 2").await.is_ok());
    suppressor.record_outgoing(turns_chat, "Turn 2").await;

    assert!(suppressor.check_outgoing(turns_chat, "Turn 3").await.is_ok());
    suppressor.record_outgoing(turns_chat, "Turn 3").await;

    // Subsequent turns 4 to 50 with completely unique text MUST ALL be rejected
    for i in 4..=50 {
        let msg = format!("Turn {} unique text to defeat deduplication", i);
        let res = suppressor.check_outgoing(turns_chat, &msg).await;
        assert!(
            matches!(
                res,
                Err(SafetyError::MaxConsecutiveRepliesExceeded {
                    consecutive_count: 3,
                    ..
                })
            ),
            "Turn {} was not rejected by consecutive turn limit!",
            i
        );
    }

    // --- Attack 5: Buyer response unlocks bot replies ---
    suppressor.record_incoming(turns_chat).await;
    assert!(suppressor.check_outgoing(turns_chat, "Turn 4").await.is_ok());
    suppressor.record_outgoing(turns_chat, "Turn 4").await;
    assert_eq!(suppressor.get_stats(turns_chat).await.unwrap().0, 1);

    // --- Attack 6: Pure punctuation / emoji collision analysis ---
    let punct_chat = "punct_chat_303";
    let p1 = "???";
    let p2 = "!!!";
    let p3 = "😊😊😊";

    let hash_p1 = AntiLoopSuppressor::hash_message(p1);
    let hash_p2 = AntiLoopSuppressor::hash_message(p2);
    let hash_p3 = AntiLoopSuppressor::hash_message(p3);

    println!(
        "[Analysis] Pure punctuation/emoji hashes: p1('???')={}, p2('!!!')={}, p3('😊')={}",
        hash_p1, hash_p2, hash_p3
    );
    assert_eq!(hash_p1, hash_p2, "All non-alphanumeric strings normalize to empty string");
    assert_eq!(hash_p2, hash_p3);

    // Verify behavior when sending pure punctuation
    assert!(suppressor.check_outgoing(punct_chat, p1).await.is_ok());
    suppressor.record_outgoing(punct_chat, p1).await;

    assert!(suppressor.check_outgoing(punct_chat, p2).await.is_ok());
    suppressor.record_outgoing(punct_chat, p2).await;

    // 3rd non-alphanumeric message gets suppressed as duplicate because both previous normalized to ""
    let p3_res = suppressor.check_outgoing(punct_chat, p3).await;
    println!("[Analysis] 3rd non-alphanumeric message result: {:?}", p3_res);
    assert!(matches!(p3_res, Err(SafetyError::DuplicateMessageSuppressed { .. })));
}

#[tokio::test]
async fn test_circuit_breaker_stress_and_state_machine() {
    let cb = Arc::new(CircuitBreaker::new(1, 3)); // 1s cooldown, 3 failures threshold

    // 1. Initial state is Closed
    assert!(cb.check_permission().await.is_ok());
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::Closed);

    // 2. Rapid simulation of 403, 429, Cloudflare Turnstile, and FunPay Captcha
    let challenges = vec![
        (403, "Cloudflare Access Denied"),
        (429, "Rate limit exceeded"),
        (200, "<html><div id='cf-turnstile'></div></html>"),
        (200, "<html><div>Подтвердите, что вы не робот</div></html>"),
    ];

    for (status, body) in challenges {
        let detected = WafInspector::inspect_raw(status, body);
        assert!(detected.is_some(), "WAF Inspector failed to detect challenge: {} {}", status, body);

        // Trip the breaker
        cb.trip(format!("{:?}", detected.unwrap())).await;

        // In Open state, 100 consecutive requests MUST ALL BE REJECTED (100% rejection)
        for req_idx in 0..100 {
            let perm = cb.check_permission().await;
            assert!(
                matches!(perm, Err(SafetyError::CircuitBreakerOpen { .. })),
                "Request {} bypassed Open circuit breaker!",
                req_idx
            );
        }

        let snap = cb.snapshot().await;
        assert!(
            matches!(snap, CircuitStateSnapshot::Open { .. }),
            "Expected Open state snapshot, got {:?}",
            snap
        );

        // Reset for next test iteration
        cb.manual_reset().await;
        assert_eq!(cb.snapshot().await, CircuitStateSnapshot::Closed);
    }

    // 3. Cooldown transition to HalfOpen and probe recovery
    cb.trip("Test Trip for Cooldown".to_string()).await;

    // Immediately after trip, requests fail
    assert!(cb.check_permission().await.is_err());

    // Sleep for cooldown duration (1.1s)
    tokio::time::sleep(Duration::from_millis(1100)).await;

    // After cooldown, first request transitions state to HalfOpen and is granted permission
    let canary_perm = cb.check_permission().await;
    assert!(canary_perm.is_ok(), "Canary probe must be permitted after cooldown");
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::HalfOpen);

    // Canary probe succeeds -> breaker transitions to Closed
    cb.record_success().await;
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::Closed);

    // Subsequent requests are cleanly permitted
    for _ in 0..10 {
        assert!(cb.check_permission().await.is_ok());
    }

    // 4. Probe failure in HalfOpen re-trips to Open
    cb.trip("Second Trip".to_string()).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert!(cb.check_permission().await.is_ok()); // transitions to HalfOpen
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::HalfOpen);

    // Probe FAILS with a challenge!
    cb.trip("Canary probe hit Cloudflare challenge".to_string()).await;
    assert!(
        matches!(cb.snapshot().await, CircuitStateSnapshot::Open { .. }),
        "Failed canary must immediately trip breaker back to Open"
    );
    assert!(cb.check_permission().await.is_err());
}

#[tokio::test]
async fn test_circuit_breaker_half_open_concurrency_race() {
    // Test behavior when multiple concurrent requests hit CircuitBreaker while in HalfOpen
    let cb = Arc::new(CircuitBreaker::new(1, 3));
    cb.trip("Concurrency Trip".to_string()).await;

    tokio::time::sleep(Duration::from_millis(1050)).await;

    // Now cooldown has elapsed.
    // Hammer check_permission with 20 concurrent tasks
    let barrier = Arc::new(Barrier::new(20));
    let mut handles = Vec::new();
    let permitted = Arc::new(AtomicUsize::new(0));

    for _ in 0..20 {
        let cb_clone = cb.clone();
        let bar = barrier.clone();
        let perm_cnt = permitted.clone();
        handles.push(tokio::spawn(async move {
            bar.wait().await;
            if cb_clone.check_permission().await.is_ok() {
                perm_cnt.fetch_add(1, Ordering::SeqCst);
            }
        }));
    }

    for h in handles {
        h.await.unwrap();
    }

    let allowed = permitted.load(Ordering::SeqCst);
    println!("[Observation] HalfOpen concurrency: {} / 20 requests permitted", allowed);
    // In current implementation, HalfOpen allows all concurrent requests until either success or failure is recorded
    assert!(allowed >= 1);
}

#[tokio::test]
async fn test_gaussian_jitter_statistical_oracle_1000_samples() {
    let jitter = GaussianJitter::new();
    let base = Duration::from_millis(1000);
    let sample_count = 1000;

    let mut samples: Vec<f64> = Vec::with_capacity(sample_count);
    let mut in_tight_bounds = 0; // [800, 1200] (±20%)
    let mut in_wide_bounds = 0;  // [650, 1350] (±35%)

    for _ in 0..sample_count {
        let duration = jitter.apply_jitter(base).await;
        let ms = duration.as_secs_f64() * 1000.0;
        samples.push(ms);

        if ms >= 800.0 && ms <= 1200.0 {
            in_tight_bounds += 1;
        }
        if ms >= 650.0 && ms <= 1350.0 {
            in_wide_bounds += 1;
        }
    }

    // 1. Strict boundary verification: 100% of samples must lie within [650, 1350] ms
    assert_eq!(
        in_wide_bounds, sample_count,
        "Every sample must strictly respect the [-35%, +35%] clamp bounds"
    );

    // 2. Compute Mean
    let sum: f64 = samples.iter().sum();
    let mean = sum / sample_count as f64;

    // 3. Compute Standard Deviation
    let variance: f64 = samples
        .iter()
        .map(|x| (x - mean).powi(2))
        .sum::<f64>()
        / (sample_count - 1) as f64;
    let std_dev = variance.sqrt();

    let min_val = samples.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_val = samples.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

    println!("========================================================");
    println!("     GAUSSIAN JITTER STATISTICAL ORACLE REPORT (N=1000)");
    println!("========================================================");
    println!("Base Duration       : 1000.00 ms");
    println!("Sample Size         : {}", sample_count);
    println!("Observed Min        : {:.2} ms", min_val);
    println!("Observed Max        : {:.2} ms", max_val);
    println!("Observed Mean       : {:.2} ms (Expected ~1000 ms)", mean);
    println!("Observed Std Dev    : {:.2} ms (Theoretical ~116.67 ms)", std_dev);
    println!(
        "Samples in ±20% [800, 1200]ms: {} ({:.1}%, theoretical ~91.3%)",
        in_tight_bounds,
        (in_tight_bounds as f64 / sample_count as f64) * 100.0
    );
    println!(
        "Samples in ±35% [650, 1350]ms: {} ({:.1}%)",
        in_wide_bounds,
        (in_wide_bounds as f64 / sample_count as f64) * 100.0
    );
    println!("========================================================");

    // Mean must center around 1000ms within ±2.5% across 1000 samples
    assert!(
        mean >= 975.0 && mean <= 1025.0,
        "Observed mean {:.2}ms drifted beyond ±2.5% tolerance",
        mean
    );

    // Standard deviation must be close to theoretical 116.67ms (within 100ms - 135ms range)
    assert!(
        std_dev >= 100.0 && std_dev <= 135.0,
        "Observed std_dev {:.2}ms outside expected normal distribution range [100, 135]",
        std_dev
    );

    // At least 85% of samples should fall within ±20%
    assert!(
        in_tight_bounds >= 850,
        "Expected at least 85% within ±20%, got {}",
        in_tight_bounds
    );

    // 4. Test calculate_jitter_offset
    let max_offset_ms = 500u64;
    let mut offset_samples: Vec<f64> = Vec::with_capacity(sample_count);
    for _ in 0..sample_count {
        let offset = jitter.calculate_jitter_offset(max_offset_ms).await;
        let ms = offset.as_millis() as f64;
        assert!(ms >= 0.0 && ms <= 500.0, "Offset {}ms out of [0, 500] range", ms);
        offset_samples.push(ms);
    }
    let offset_mean = offset_samples.iter().sum::<f64>() / sample_count as f64;
    println!("Offset Mean (max=500ms): {:.2} ms (Expected ~250 ms)", offset_mean);
    assert!(
        offset_mean >= 220.0 && offset_mean <= 280.0,
        "Offset mean {:.2}ms drifted outside expected range [220, 280]",
        offset_mean
    );
}
