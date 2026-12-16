export function everyInterval(run: () => unknown, ms: number) {
  const timer = setInterval(run, ms);
  return () => clearInterval(timer);
}

export function expiring<T>(set: (value: T | null) => void, ms: number) {
  let timer: ReturnType<typeof setTimeout>;
  return (value: T) => {
    set(value);
    clearTimeout(timer);
    timer = setTimeout(() => set(null), ms);
  };
}
