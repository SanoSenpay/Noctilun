/**
 * Noctilun Declarative UI Block System
 * Full declarative tree schema for plugins (Sections 7.1 - 7.5 of Noctilun specification).
 */

import type { WindowPosition, WindowSize } from './types.js';

export type BlockType =
  // Containers
  | 'row'
  | 'column'
  | 'card'
  | 'tabs'
  // Content & Typography
  | 'heading'
  | 'text'
  | 'markdown'
  | 'code'
  | 'divider'
  | 'badge'
  | 'image'
  // Interactive Controls
  | 'button'
  | 'input'
  | 'textarea'
  | 'select'
  | 'toggle'
  | 'slider'
  // Data Presentation
  | 'table'
  | 'list'
  | 'progress'
  | 'chart';

export interface BaseBlock {
  type: BlockType;
  id?: string;
  visible?: boolean;
}

// -------------------------------- Containers --------------------------------

export interface RowBlock extends BaseBlock {
  type: 'row';
  children: UiBlock[];
  gap?: number; // 4px grid multiple (4, 8, 12, 16...)
  align?: 'start' | 'center' | 'end' | 'stretch';
  justify?: 'start' | 'center' | 'end' | 'between';
  wrap?: boolean;
}

export interface ColumnBlock extends BaseBlock {
  type: 'column';
  children: UiBlock[];
  gap?: number;
  align?: 'start' | 'center' | 'end' | 'stretch';
}

export interface CardBlock extends BaseBlock {
  type: 'card';
  title?: string;
  subtitle?: string;
  icon?: string;
  children: UiBlock[];
  padding?: boolean;
  border?: boolean;
}

export interface TabItem {
  id: string;
  label: string;
  icon?: string;
  badge?: string | number;
  children: UiBlock[];
}

export interface TabsBlock extends BaseBlock {
  type: 'tabs';
  activeTab?: string;
  tabs: TabItem[];
}

// --------------------------- Content & Typography ---------------------------

export interface HeadingBlock extends BaseBlock {
  type: 'heading';
  level: 1 | 2 | 3 | 4;
  text: string;
}

export interface TextBlock extends BaseBlock {
  type: 'text';
  text: string;
  variant?: 'primary' | 'secondary' | 'tertiary' | 'muted' | 'success' | 'warning' | 'danger';
  mono?: boolean;
}

export interface MarkdownBlock extends BaseBlock {
  type: 'markdown';
  content: string;
}

export interface CodeBlock extends BaseBlock {
  type: 'code';
  code: string;
  language?: string;
}

export interface DividerBlock extends BaseBlock {
  type: 'divider';
  direction?: 'horizontal' | 'vertical';
}

export interface BadgeBlock extends BaseBlock {
  type: 'badge';
  text: string;
  variant?: 'neutral' | 'success' | 'warning' | 'danger' | 'accent';
}

export interface ImageBlock extends BaseBlock {
  type: 'image';
  src: string;
  alt?: string;
  width?: number;
  height?: number;
  radius?: number;
}

// --------------------------- Interactive Controls ---------------------------

export interface ButtonBlock extends BaseBlock {
  type: 'button';
  label: string;
  variant?: 'primary' | 'secondary' | 'danger' | 'ghost';
  action: string; // Action ID sent back to plugin event listener
  icon?: string;
  disabled?: boolean;
}

export interface InputBlock extends BaseBlock {
  type: 'input';
  key: string;
  label?: string;
  placeholder?: string;
  inputType?: 'text' | 'password' | 'number';
  defaultValue?: string | number;
  hint?: string;
}

export interface TextareaBlock extends BaseBlock {
  type: 'textarea';
  key: string;
  label?: string;
  placeholder?: string;
  rows?: number;
  defaultValue?: string;
  hint?: string;
}

export interface SelectOption {
  label: string;
  value: string | number;
}

export interface SelectBlock extends BaseBlock {
  type: 'select';
  key: string;
  label?: string;
  options: SelectOption[];
  defaultValue?: string | number;
  hint?: string;
}

export interface ToggleBlock extends BaseBlock {
  type: 'toggle';
  key: string;
  label: string;
  description?: string;
  defaultValue?: boolean;
}

export interface SliderBlock extends BaseBlock {
  type: 'slider';
  key: string;
  label: string;
  min: number;
  max: number;
  step?: number;
  defaultValue?: number;
  unit?: string;
}

// ----------------------------- Data & Analytics -----------------------------

export interface TableColumn {
  id: string;
  header: string;
  align?: 'left' | 'center' | 'right';
  width?: string;
}

export interface TableBlock extends BaseBlock {
  type: 'table';
  columns: TableColumn[];
  rows: Record<string, any>[];
}

export interface ListItem {
  id: string;
  title: string;
  subtitle?: string;
  icon?: string;
  badge?: string;
  action?: string;
}

export interface ListBlock extends BaseBlock {
  type: 'list';
  items: ListItem[];
}

export interface ProgressBlock extends BaseBlock {
  type: 'progress';
  value: number;
  max?: number;
  label?: string;
  variant?: 'accent' | 'success' | 'warning';
}

export interface ChartPoint {
  label: string;
  value: number;
  secondaryValue?: number;
}

export interface ChartBlock extends BaseBlock {
  type: 'chart';
  chartType: 'line' | 'bar';
  points: ChartPoint[];
  height?: number;
}

export type UiBlock =
  | RowBlock
  | ColumnBlock
  | CardBlock
  | TabsBlock
  | HeadingBlock
  | TextBlock
  | MarkdownBlock
  | CodeBlock
  | DividerBlock
  | BadgeBlock
  | ImageBlock
  | ButtonBlock
  | InputBlock
  | TextareaBlock
  | SelectBlock
  | ToggleBlock
  | SliderBlock
  | TableBlock
  | ListBlock
  | ProgressBlock
  | ChartBlock;

export interface UiWindowDescriptor {
  title: string;
  size?: WindowSize;
  position?: WindowPosition;
  hotkey?: string;
  root: UiBlock;
}

// ============================================================================
// Fluent UI Builder Helpers for developers
// ============================================================================

export const ui = {
  row: (children: UiBlock[], opts?: Partial<Omit<RowBlock, 'type' | 'children'>>): RowBlock => ({
    type: 'row',
    children,
    ...opts,
  }),

  column: (children: UiBlock[], opts?: Partial<Omit<ColumnBlock, 'type' | 'children'>>): ColumnBlock => ({
    type: 'column',
    children,
    ...opts,
  }),

  card: (title: string, children: UiBlock[], opts?: Partial<Omit<CardBlock, 'type' | 'title' | 'children'>>): CardBlock => ({
    type: 'card',
    title,
    children,
    ...opts,
  }),

  tabs: (tabs: TabItem[], activeTab?: string): TabsBlock => ({
    type: 'tabs',
    activeTab: activeTab ?? tabs[0]?.id,
    tabs,
  }),

  heading: (text: string, level: 1 | 2 | 3 | 4 = 2): HeadingBlock => ({
    type: 'heading',
    level,
    text,
  }),

  text: (text: string, variant?: TextBlock['variant'], mono = false): TextBlock => ({
    type: 'text',
    text,
    variant,
    mono,
  }),

  markdown: (content: string): MarkdownBlock => ({
    type: 'markdown',
    content,
  }),

  button: (label: string, action: string, variant: ButtonBlock['variant'] = 'secondary'): ButtonBlock => ({
    type: 'button',
    label,
    action,
    variant,
  }),

  toggle: (key: string, label: string, defaultValue = false, description?: string): ToggleBlock => ({
    type: 'toggle',
    key,
    label,
    defaultValue,
    description,
  }),

  input: (key: string, label: string, placeholder?: string, defaultValue?: string): InputBlock => ({
    type: 'input',
    key,
    label,
    placeholder,
    defaultValue,
  }),

  select: (key: string, label: string, options: SelectOption[], defaultValue?: string | number): SelectBlock => ({
    type: 'select',
    key,
    label,
    options,
    defaultValue,
  }),

  slider: (key: string, label: string, min: number, max: number, defaultValue = min, unit?: string): SliderBlock => ({
    type: 'slider',
    key,
    label,
    min,
    max,
    defaultValue,
    unit,
  }),

  badge: (text: string, variant: BadgeBlock['variant'] = 'neutral'): BadgeBlock => ({
    type: 'badge',
    text,
    variant,
  }),

  divider: (): DividerBlock => ({
    type: 'divider',
  }),

  chart: (points: ChartPoint[], chartType: 'line' | 'bar' = 'line'): ChartBlock => ({
    type: 'chart',
    chartType,
    points,
  }),
};
