// Owned, shadcn-style primitives. Large touch targets (≥ 44 px), visible focus,
// nothing that only works on hover.
import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import { X } from "lucide-react";
import {
  forwardRef,
  useEffect,
  useRef,
  type ButtonHTMLAttributes,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
} from "react";

export const cn = (...c: ClassValue[]) => twMerge(clsx(c));

type Variant = "primary" | "secondary" | "ghost" | "navy" | "danger" | "mint";
type Size = "sm" | "md" | "lg" | "xl";

const variants: Record<Variant, string> = {
  primary:
    "bg-red-500 text-white shadow-[0_3px_0_var(--color-red-700)] hover:bg-red-600 active:translate-y-[2px] active:shadow-[0_1px_0_var(--color-red-700)]",
  secondary:
    "bg-[var(--surface)] text-[var(--ink)] border border-[var(--line)] shadow-[0_2px_0_var(--line)] hover:bg-[var(--surface-2)] active:translate-y-[1px]",
  ghost: "text-[var(--ink-soft)] hover:bg-[var(--surface-2)] hover:text-[var(--ink)]",
  navy: "bg-navy-800 text-cream-50 shadow-[0_3px_0_var(--color-navy-950)] hover:bg-navy-700 active:translate-y-[2px] dark:bg-navy-600",
  danger: "bg-[var(--surface)] text-red-600 border border-red-100 hover:bg-red-50 dark:border-red-700/40 dark:hover:bg-red-700/20",
  mint: "bg-mint-600 text-white shadow-[0_3px_0_#2b744f] hover:bg-mint-400 active:translate-y-[2px]",
};

const sizes: Record<Size, string> = {
  sm: "h-10 px-3.5 text-sm gap-1.5 rounded-xl",
  md: "h-12 px-5 text-[15px] gap-2 rounded-2xl",
  lg: "h-14 px-6 text-base gap-2.5 rounded-2xl",
  xl: "h-[72px] px-10 text-xl gap-3 rounded-3xl tracking-wide",
};

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  icon?: ReactNode;
  loading?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  ({ variant = "secondary", size = "md", icon, loading, className, children, disabled, ...rest }, ref) => (
    <button
      ref={ref}
      disabled={disabled || loading}
      className={cn(
        "inline-flex shrink-0 select-none items-center justify-center font-bold transition-all duration-150 disabled:cursor-not-allowed disabled:opacity-50",
        variants[variant],
        sizes[size],
        className,
      )}
      {...rest}
    >
      {loading ? <Spinner /> : icon}
      {children}
    </button>
  ),
);
Button.displayName = "Button";

export function IconButton({ label, className, ...rest }: ButtonProps & { label: string }) {
  return <Button aria-label={label} title={label} className={cn("aspect-square px-0", className)} {...rest} />;
}

export function Spinner({ className }: { className?: string }) {
  return (
    <span
      className={cn("inline-block h-4 w-4 animate-spin rounded-full border-2 border-current border-r-transparent", className)}
      aria-hidden
    />
  );
}

export function Card({ className, children, ...rest }: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div className={cn("rounded-3xl border border-[var(--line)] bg-[var(--surface)] shadow-[var(--shadow-card)]", className)} {...rest}>
      {children}
    </div>
  );
}

export function Badge({
  children,
  tone = "neutral",
  className,
}: {
  children: ReactNode;
  tone?: "neutral" | "red" | "navy" | "mint" | "gold" | "sky";
  className?: string;
}) {
  const tones = {
    neutral: "bg-[var(--surface-2)] text-[var(--ink-soft)]",
    red: "bg-red-50 text-red-600 dark:bg-red-700/25 dark:text-red-100",
    navy: "bg-navy-800 text-cream-50 dark:bg-navy-600",
    mint: "bg-mint-100 text-mint-600 dark:bg-mint-600/25 dark:text-mint-100",
    gold: "bg-gold-100 text-gold-600 dark:bg-gold-600/25 dark:text-gold-100",
    sky: "bg-sky-100 text-navy-600 dark:bg-sky-500/20 dark:text-sky-100",
  };
  return (
    <span className={cn("inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-extrabold uppercase tracking-wide", tones[tone], className)}>
      {children}
    </span>
  );
}

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement> & { icon?: ReactNode }>(
  ({ className, icon, ...rest }, ref) => (
    <label className={cn("relative flex h-12 items-center", className)}>
      {icon && <span className="pointer-events-none absolute left-4 text-[var(--ink-faint)]">{icon}</span>}
      <input
        ref={ref}
        className={cn(
          "h-full w-full rounded-2xl border border-[var(--line)] bg-[var(--surface)] px-4 text-[15px] font-semibold text-[var(--ink)] placeholder:font-medium placeholder:text-[var(--ink-faint)] focus:border-red-400",
          icon && "pl-11",
        )}
        {...rest}
      />
    </label>
  ),
);
Input.displayName = "Input";

export function Select({ className, children, ...rest }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <select
      className={cn(
        "h-12 appearance-none rounded-2xl border border-[var(--line)] bg-[var(--surface)] bg-[length:14px] bg-[right_14px_center] bg-no-repeat pl-4 pr-10 text-[15px] font-bold text-[var(--ink)]",
        className,
      )}
      style={{
        backgroundImage:
          "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%236b7899' stroke-width='3' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E\")",
      }}
      {...rest}
    >
      {children}
    </select>
  );
}

export function Switch({
  checked,
  onChange,
  label,
  description,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="flex w-full items-center justify-between gap-6 rounded-2xl px-4 py-3.5 text-left transition hover:bg-[var(--surface-2)] disabled:opacity-50"
    >
      <span>
        <span className="block font-bold">{label}</span>
        {description && <span className="mt-0.5 block text-sm text-[var(--ink-soft)]">{description}</span>}
      </span>
      <span className={cn("relative h-8 w-14 shrink-0 rounded-full transition", checked ? "bg-mint-600" : "bg-[var(--line)]")}>
        <span
          className={cn(
            "absolute top-1 h-6 w-6 rounded-full bg-white shadow transition-all",
            checked ? "left-7" : "left-1",
          )}
        />
      </span>
    </button>
  );
}

export function Segmented<T extends string>({
  value,
  onChange,
  options,
  className,
}: {
  value: T;
  onChange: (v: T) => void;
  options: { value: T; label: ReactNode; icon?: ReactNode }[];
  className?: string;
}) {
  return (
    <div className={cn("inline-flex rounded-2xl border border-[var(--line)] bg-[var(--surface-2)] p-1", className)} role="tablist">
      {options.map((o) => (
        <button
          key={o.value}
          role="tab"
          aria-selected={value === o.value}
          onClick={() => onChange(o.value)}
          className={cn(
            "flex h-10 items-center gap-2 rounded-xl px-4 text-sm font-extrabold transition",
            value === o.value ? "bg-[var(--surface)] text-red-600 shadow-sm dark:text-red-400" : "text-[var(--ink-soft)] hover:text-[var(--ink)]",
          )}
        >
          {o.icon}
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Progress({ value, tone = "red", className }: { value: number; tone?: "red" | "mint" | "gold" | "sky"; className?: string }) {
  const tones = { red: "bg-red-500", mint: "bg-mint-600", gold: "bg-gold-400", sky: "bg-sky-500" };
  return (
    <div className={cn("h-2.5 w-full overflow-hidden rounded-full bg-[var(--surface-2)]", className)}>
      <div
        className={cn("h-full rounded-full transition-[width] duration-500 ease-out", tones[tone])}
        style={{ width: `${Math.max(0, Math.min(100, value))}%` }}
      />
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cn("pc-skeleton rounded-2xl", className)} />;
}

export function EmptyState({ icon, title, children, action }: { icon: ReactNode; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center rounded-3xl border-2 border-dashed border-[var(--line)] px-8 py-14 text-center">
      <div className="mb-4 grid h-16 w-16 place-items-center rounded-full bg-red-50 text-red-500 dark:bg-red-700/20">{icon}</div>
      <h3 className="text-xl font-extrabold">{title}</h3>
      {children && <div className="mt-2 max-w-xl text-[15px] text-[var(--ink-soft)]">{children}</div>}
      {action && <div className="mt-6">{action}</div>}
    </div>
  );
}

export function SectionTitle({ children, action, className }: { children: ReactNode; action?: ReactNode; className?: string }) {
  return (
    <div className={cn("mb-4 flex items-center justify-between gap-4", className)}>
      <h2 className="text-xl font-black tracking-tight">{children}</h2>
      {action}
    </div>
  );
}

export function Field({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className="space-y-1.5">
      <div className="text-sm font-extrabold text-[var(--ink-soft)]">{label}</div>
      {children}
      {hint && <div className="text-xs text-[var(--ink-faint)]">{hint}</div>}
    </div>
  );
}

export function Notice({ tone = "sky", icon, children, className }: { tone?: "sky" | "gold" | "red" | "mint"; icon?: ReactNode; children: ReactNode; className?: string }) {
  const tones = {
    sky: "bg-sky-100 text-navy-700 dark:bg-sky-500/15 dark:text-sky-100",
    gold: "bg-gold-100 text-[#7a5410] dark:bg-gold-600/20 dark:text-gold-100",
    red: "bg-red-50 text-red-700 dark:bg-red-700/20 dark:text-red-100",
    mint: "bg-mint-100 text-mint-600 dark:bg-mint-600/20 dark:text-mint-100",
  };
  return (
    <div className={cn("flex gap-3 rounded-2xl px-4 py-3 text-[15px] font-semibold", tones[tone], className)}>
      {icon && <span className="mt-0.5 shrink-0">{icon}</span>}
      <div className="min-w-0">{children}</div>
    </div>
  );
}

export function Dialog({
  open,
  onClose,
  title,
  children,
  footer,
  wide,
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  // Keep the latest onClose without re-running the focus effect on every render.
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    const t = setTimeout(() => {
      // Prefer the field marked data-autofocus; otherwise the first control after the header.
      const first =
        ref.current?.querySelector<HTMLElement>("[data-autofocus]") ??
        ref.current?.querySelector<HTMLElement>(".overflow-y-auto button, .overflow-y-auto input, .overflow-y-auto select") ??
        ref.current?.querySelector<HTMLElement>("button");
      first?.focus();
    }, 30);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        closeRef.current();
      }
    };
    const el = ref.current;
    const onNavClose = () => closeRef.current();
    window.addEventListener("keydown", onKey, true);
    el?.addEventListener("nav-close", onNavClose);
    return () => {
      clearTimeout(t);
      window.removeEventListener("keydown", onKey, true);
      el?.removeEventListener("nav-close", onNavClose);
      prev?.focus?.();
    };
  }, [open]);
  if (!open) return null;
  return (
    <div
      className="pc-fade-in fixed inset-0 z-50 grid place-items-center bg-navy-950/55 p-6 backdrop-blur-sm"
      onPointerDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        ref={ref}
        data-nav-trap
        role="dialog"
        aria-modal="true"
        className={cn(
          "pc-pop-in flex max-h-[calc(100vh-48px)] w-full flex-col overflow-hidden rounded-3xl border border-[var(--line)] bg-[var(--surface)] shadow-[var(--shadow-lift)]",
          wide ? "max-w-3xl" : "max-w-lg",
        )}
      >
        <div className="pc-roof flex items-center justify-between px-6 py-4 text-white">
          <h2 className="text-lg font-black">{title}</h2>
          <button onClick={onClose} className="grid h-10 w-10 place-items-center rounded-xl hover:bg-white/15" aria-label="Close">
            <X size={22} />
          </button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">{children}</div>
        {footer && <div className="flex justify-end gap-3 border-t border-[var(--line)] bg-[var(--surface-2)]/50 px-6 py-4">{footer}</div>}
      </div>
    </div>
  );
}

export function Stat({ label, value, sub, icon, tone = "red" }: { label: string; value: ReactNode; sub?: ReactNode; icon?: ReactNode; tone?: "red" | "mint" | "gold" | "sky" | "navy" }) {
  const tones = {
    red: "bg-red-50 text-red-500 dark:bg-red-700/20",
    mint: "bg-mint-100 text-mint-600 dark:bg-mint-600/20",
    gold: "bg-gold-100 text-gold-600 dark:bg-gold-600/20",
    sky: "bg-sky-100 text-sky-500 dark:bg-sky-500/20",
    navy: "bg-navy-50 text-navy-600 dark:bg-navy-600/30 dark:text-navy-100",
  };
  return (
    <Card className="flex items-center gap-4 p-5">
      {icon && <div className={cn("grid h-12 w-12 shrink-0 place-items-center rounded-2xl", tones[tone])}>{icon}</div>}
      <div className="min-w-0">
        <div className="text-[13px] font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">{label}</div>
        <div className="text-2xl font-black leading-tight">{value}</div>
        {sub && <div className="truncate text-sm text-[var(--ink-soft)]">{sub}</div>}
      </div>
    </Card>
  );
}
