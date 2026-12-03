use funpay_client::safety::*;
use funpay_client::FunPayClient;
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn test_token_bucket_rate_limiter_pacing() {
    let limiter = TokenBucketRateLimiter::new();
    let account = "seller_acc_1";

    // Immediate acquisition succeeds within capacity (ChatMessage capacity = 2)
    assert!(limiter.try_acquire(account, ActionType::ChatMessage).await.is_ok());

    // Second message: min_interval between chat messages is 2000ms, so immediate try_acquire fails with wait duration
    let second_try = limiter.try_acquire(account, ActionType::ChatMessage).await;
    assert!(second_try.is_err(), "Must enforce min_interval between consecutive chat messages");
    if let Err(wait) = second_try {
        assert!(wait > Duration::ZERO && wait <= Duration::from_millis(2000));
    }

    // Checking tokens
    let (global_tokens, account_tokens) = limiter.get_available_tokens(account, ActionType::ChatMessage).await;
    assert!(global_tokens <= 10.0);
    assert!(account_tokens <= 2.0);
}

#[tokio::test]
async fn test_gaussian_jitter_bounds_and_distribution() {
    let jitter = GaussianJitter::new();
    let base = Duration::from_millis(1000);

    let mut samples = Vec::with_capacity(500);
    for _ in 0..500 {
        let jittered = jitter.apply_jitter(base).await;
        let millis = jittered.as_millis() as f64;
        // Strict boundary assertion: ±35% means factor between [0.65, 1.35]
        assert!(millis >= 649.0 && millis <= 1351.0, "Jittered delay {}ms out of bounds [650, 1350]", millis);
        samples.push(millis);
    }

    // Verify statistical mean centers around 1000ms (within ±5% tolerance across 500 samples)
    let mean: f64 = samples.iter().sum::<f64>() / samples.len() as f64;
    assert!(mean >= 950.0 && mean <= 1050.0, "Mean {}ms must be close to base 1000ms", mean);
}

#[tokio::test]
async fn test_typing_simulator_heuristics() {
    let sim = TypingSimulator::new(300); // 300 CPM

    // Short message
    let short_delay = sim.calculate_base_delay_ms("Hi!");
    assert!(short_delay >= 800.0 && short_delay <= 1500.0);

    // Medium message (~30 characters)
    let med_delay = sim.calculate_base_delay_ms("Thank you for your order, processing now.");
    assert!(med_delay > short_delay);

    // Very long message (digital key template > 200 characters)
    let long_text = "Here is your activation code: AAAA-BBBB-CCCC-DDDD. Please follow instructions: 1. Launch client. 2. Redeem key in menu. 3. Confirm order delivery on FunPay. Thank you for shopping with us! Have a wonderful day!";
    let long_delay = sim.calculate_base_delay_ms(long_text);
    // Paste heuristic accelerates past 50 chars, but stays bounded <= 5000ms
    assert!(long_delay <= 5000.0);
    assert!(long_delay >= med_delay);

    // Bounded clamp check
    let delay_with_jitter = sim.calculate_typing_delay("Key delivery").await;
    assert!(delay_with_jitter >= Duration::from_millis(650));
    assert!(delay_with_jitter <= Duration::from_millis(6750));
}

#[tokio::test]
async fn test_anti_loop_duplicate_message_suppression() {
    let suppressor = AntiLoopSuppressor::new(60, 2, 5);
    let chat_id = "chat_test_duplicate";
    let message = "Здравствуйте! Ваш заказ принят в обработку.";

    // First message allowed
    assert!(suppressor.check_outgoing(chat_id, message).await.is_ok());
    suppressor.record_outgoing(chat_id, message).await;

    // Second identical message allowed (max_duplicates = 2)
    assert!(suppressor.check_outgoing(chat_id, message).await.is_ok());
    suppressor.record_outgoing(chat_id, message).await;

    // Third identical message within window MUST be rejected
    let third_attempt = suppressor.check_outgoing(chat_id, message).await;
    assert!(matches!(
        third_attempt,
        Err(SafetyError::DuplicateMessageSuppressed { .. })
    ));

    // Minor variations in spacing, case, and punctuation should still be detected as duplicate
    let variation = "здравствуйте!  ваш заказ принят в обработку... ";
    let variation_attempt = suppressor.check_outgoing(chat_id, variation).await;
    assert!(matches!(
        variation_attempt,
        Err(SafetyError::DuplicateMessageSuppressed { .. })
    ));

    // Completely different message should be permitted
    let different_message = "Товар уже доставлен, приятной игры!";
    assert!(suppressor.check_outgoing(chat_id, different_message).await.is_ok());
}

#[tokio::test]
async fn test_anti_loop_consecutive_turn_capping_and_reset() {
    let suppressor = AntiLoopSuppressor::new(60, 10, 3);
    let chat_id = "chat_test_consecutive";

    // Turn 1
    assert!(suppressor.check_outgoing(chat_id, "Message 1").await.is_ok());
    suppressor.record_outgoing(chat_id, "Message 1").await;

    // Turn 2
    assert!(suppressor.check_outgoing(chat_id, "Message 2").await.is_ok());
    suppressor.record_outgoing(chat_id, "Message 2").await;

    // Turn 3
    assert!(suppressor.check_outgoing(chat_id, "Message 3").await.is_ok());
    suppressor.record_outgoing(chat_id, "Message 3").await;

    // Turn 4 (Exceeds max_consecutive = 3 without buyer response)
    let turn4 = suppressor.check_outgoing(chat_id, "Message 4").await;
    assert!(matches!(
        turn4,
        Err(SafetyError::MaxConsecutiveRepliesExceeded { .. })
    ));

    // Buyer replies: incoming message arrives
    suppressor.record_incoming(chat_id).await;

    // After buyer response, bot is unlocked to send again!
    assert!(suppressor.check_outgoing(chat_id, "Message 4").await.is_ok());
}

#[tokio::test]
async fn test_circuit_breaker_trip_on_403_and_recovery() {
    let cb = CircuitBreaker::new(1, 5); // 1 second cooldown for fast unit testing

    // Initial state is Closed
    assert!(cb.check_permission().await.is_ok());
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::Closed);

    // Immediate trip on Cloudflare 403 or Captcha
    cb.trip("Cloudflare 403 Forbidden".to_string()).await;

    // In Open state, requests are blocked
    let open_check = cb.check_permission().await;
    assert!(matches!(open_check, Err(SafetyError::CircuitBreakerOpen { .. })));

    // Wait for cooldown (1 second)
    tokio::time::sleep(Duration::from_millis(1050)).await;

    // After cooldown, pre-flight transitions to HalfOpen and allows canary request
    assert!(cb.check_permission().await.is_ok());

    // Canary succeeds: circuit breaker returns to Closed
    cb.record_success().await;
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::Closed);
    assert!(cb.check_permission().await.is_ok());
}

#[tokio::test]
async fn test_circuit_breaker_exponential_backoff_in_half_open() {
    let cb = CircuitBreaker::new(1, 3);
    assert_eq!(cb.current_cooldown().await, None);

    // Initial trip from Closed: cooldown = base_cooldown (1s)
    cb.trip("Initial 403 Challenge".to_string()).await;
    assert_eq!(cb.current_cooldown().await, Some(Duration::from_secs(1)));

    // Wait for cooldown to expire
    tokio::time::sleep(Duration::from_millis(1050)).await;

    // Transition to HalfOpen
    assert!(cb.check_permission().await.is_ok());
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::HalfOpen);
    assert_eq!(cb.current_cooldown().await, Some(Duration::from_secs(1)));

    // Failed canary trip from HalfOpen: cooldown doubles to 2s
    cb.trip("Canary failed with 403".to_string()).await;
    assert_eq!(cb.current_cooldown().await, Some(Duration::from_secs(2)));

    // Must be Open with 2s cooldown
    assert!(cb.check_permission().await.is_err());

    // Wait 2.05s for second cooldown to expire
    tokio::time::sleep(Duration::from_millis(2050)).await;

    // Transition to HalfOpen again
    assert!(cb.check_permission().await.is_ok());
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::HalfOpen);
    assert_eq!(cb.current_cooldown().await, Some(Duration::from_secs(2)));

    // Failed canary trip again from HalfOpen: cooldown doubles to 4s
    cb.trip("Canary failed with Captcha".to_string()).await;
    assert_eq!(cb.current_cooldown().await, Some(Duration::from_secs(4)));
}

#[tokio::test]
async fn test_circuit_breaker_failure_threshold_and_manual_reset() {
    let cb = CircuitBreaker::new(60, 3); // 3 consecutive failures threshold

    cb.record_failure("Network timeout 1").await;
    assert!(cb.check_permission().await.is_ok());

    cb.record_failure("Network timeout 2").await;
    assert!(cb.check_permission().await.is_ok());

    // 3rd failure trips the breaker!
    cb.record_failure("Network timeout 3").await;
    assert!(matches!(
        cb.check_permission().await,
        Err(SafetyError::CircuitBreakerOpen { .. })
    ));

    // Manual administrative reset
    cb.manual_reset().await;
    assert_eq!(cb.snapshot().await, CircuitStateSnapshot::Closed);
    assert!(cb.check_permission().await.is_ok());
}

#[test]
fn test_waf_inspector_detection() {
    // 429
    assert_eq!(
        WafInspector::inspect_raw(429, ""),
        Some(ChallengeType::RateLimit429)
    );

    // 403
    assert_eq!(
        WafInspector::inspect_raw(403, "Access Denied"),
        Some(ChallengeType::CloudflareBlock403)
    );

    // Cloudflare Turnstile
    let cf_html = "<html><body><div id='cf-turnstile' data-sitekey='xxx'></div></body></html>";
    assert_eq!(
        WafInspector::inspect_raw(200, cf_html),
        Some(ChallengeType::CloudflareTurnstile)
    );

    // FunPay Captcha
    let fp_html = "<html><body><div>Подтвердите, что вы не робот</div></body></html>";
    assert_eq!(
        WafInspector::inspect_raw(200, fp_html),
        Some(ChallengeType::FunPayCaptcha)
    );

    // Account suspended
    let banned_html = "<html><body><div>Ваш аккаунт заблокирован администратором</div></body></html>";
    assert_eq!(
        WafInspector::inspect_raw(200, banned_html),
        Some(ChallengeType::AccountSuspended)
    );

    // Clean response
    let clean_html = "<html><body><div class='chat-list'>Welcome</div></body></html>";
    assert_eq!(WafInspector::inspect_raw(200, clean_html), None);
}

#[tokio::test]
async fn test_funpay_client_integrated_safety_pipeline() {
    // Instantiate client with test safety configuration (zero artificial delays for fast execution)
    let safety = Arc::new(SafetyGuardrails::new(SafetyConfig::fast_test()));
    let client = FunPayClient::with_safety(safety.clone());

    // Send mock messages
    let msg1 = client
        .send_message("mock_test_seller", "chat_integration_1", "Test reply 1")
        .await
        .expect("Message 1 failed");
    assert_eq!(msg1.text, "Test reply 1");

    let msg2 = client
        .send_message("mock_test_seller", "chat_integration_1", "Test reply 2")
        .await
        .expect("Message 2 failed");
    assert_eq!(msg2.text, "Test reply 2");

    // Trip circuit breaker manually to simulate an active platform challenge
    safety.circuit_breaker.trip("Simulated 403 Challenge".to_string()).await;

    // Subsequent message attempt must be immediately rejected by the safety engine
    let blocked_msg = client
        .send_message("mock_test_seller", "chat_integration_1", "Test reply 3")
        .await;
    assert!(blocked_msg.is_err());
    let err_msg = blocked_msg.err().unwrap().to_string();
    assert!(err_msg.contains("Circuit breaker is OPEN"));

    // Reset and confirm traffic resumes
    safety.circuit_breaker.manual_reset().await;
    let resumed_msg = client
        .send_message("mock_test_seller", "chat_integration_1", "Test reply 4")
        .await;
    assert!(resumed_msg.is_ok());
}

#[tokio::test]
async fn test_all_polling_and_auth_methods_guardrails_integration() {
    let safety = Arc::new(SafetyGuardrails::new(SafetyConfig::fast_test()));
    let client = FunPayClient::with_safety(safety.clone());
    let account = "mock_integration_tester";

    // 1. All methods succeed when circuit breaker is Closed
    let auth_res = client.authenticate(account).await;
    assert!(auth_res.is_ok(), "authenticate must succeed when breaker is Closed");

    let chats_res = client.get_chats(account).await;
    assert!(chats_res.is_ok(), "get_chats must succeed when breaker is Closed");

    let details_res = client.get_chat_details(account, "chat_101").await;
    assert!(details_res.is_ok(), "get_chat_details must succeed when breaker is Closed");

    let orders_res = client.get_sales_orders(account).await;
    assert!(orders_res.is_ok(), "get_sales_orders must succeed when breaker is Closed");

    // 2. Verify token consumption across different action types
    let (_, general_tok) = safety.rate_limiter.get_available_tokens(account, ActionType::GeneralHttp).await;
    let (_, chats_tok) = safety.rate_limiter.get_available_tokens(account, ActionType::PollChats).await;
    let (_, hist_tok) = safety.rate_limiter.get_available_tokens(account, ActionType::ChatHistory).await;
    let (_, orders_tok) = safety.rate_limiter.get_available_tokens(account, ActionType::PollOrders).await;

    assert!(general_tok < 4.0, "GeneralHttp token must be consumed: got {}", general_tok);
    assert!(chats_tok < 5.0, "PollChats token must be consumed: got {}", chats_tok);
    assert!(hist_tok < 10.0, "ChatHistory token must be consumed: got {}", hist_tok);
    assert!(orders_tok < 3.0, "PollOrders token must be consumed: got {}", orders_tok);

    // 3. Trip the circuit breaker
    safety.circuit_breaker.trip("Cloudflare 403 security challenge".to_string()).await;
    assert!(matches!(safety.circuit_breaker.snapshot().await, CircuitStateSnapshot::Open { .. }));

    // 4. All 4 methods MUST be immediately blocked by the circuit breaker
    let auth_blocked = client.authenticate(account).await;
    assert!(auth_blocked.is_err());
    assert!(auth_blocked.unwrap_err().to_string().contains("Circuit breaker is OPEN"));

    let chats_blocked = client.get_chats(account).await;
    assert!(chats_blocked.is_err());
    assert!(chats_blocked.unwrap_err().to_string().contains("Circuit breaker is OPEN"));

    let details_blocked = client.get_chat_details(account, "chat_101").await;
    assert!(details_blocked.is_err());
    assert!(details_blocked.unwrap_err().to_string().contains("Circuit breaker is OPEN"));

    let orders_blocked = client.get_sales_orders(account).await;
    assert!(orders_blocked.is_err());
    assert!(orders_blocked.unwrap_err().to_string().contains("Circuit breaker is OPEN"));

    // 5. Test incoming chat resets consecutive turn counter
    let chat_id = "test_turn_chat_99";
    for i in 1..=3 {
        assert!(safety.anti_loop.check_outgoing(chat_id, &format!("Bot {}", i)).await.is_ok());
        safety.anti_loop.record_outgoing(chat_id, &format!("Bot {}", i)).await;
    }
    // 4th turn blocked
    assert!(safety.anti_loop.check_outgoing(chat_id, "Bot 4").await.is_err());
    // Incoming buyer message unlocks
    safety.record_chat_incoming(chat_id).await;
    assert!(safety.anti_loop.check_outgoing(chat_id, "Bot 4").await.is_ok());

    // 6. Reset circuit breaker restores all operations
    safety.circuit_breaker.manual_reset().await;
    let resumed_acc = "mock_resumed_tester";
    assert!(client.authenticate(resumed_acc).await.is_ok());
    assert!(client.get_chats(resumed_acc).await.is_ok());
    assert!(client.get_chat_details(resumed_acc, "chat_101").await.is_ok());
    assert!(client.get_sales_orders(resumed_acc).await.is_ok());
}
