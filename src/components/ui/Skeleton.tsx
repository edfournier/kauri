export function Skeleton({ className = "" }: { className?: string }) {
    return <div aria-hidden="true" className={`animate-shimmer rounded-md bg-tint/[0.07] ${className}`} />;
}
