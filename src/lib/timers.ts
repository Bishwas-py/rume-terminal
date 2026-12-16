export function everyInterval(run: () => unknown, ms: number) {
  const timer = setInterval(run, ms);
  return () => clearInterval(timer);
}
