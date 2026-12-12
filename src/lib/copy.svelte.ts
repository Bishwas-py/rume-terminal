export function copier() {
  let last = $state('');
  return {
    is: (t: string) => last === t,
    copy(t: string) {
      navigator.clipboard.writeText(t);
      last = t;
      setTimeout(() => last === t && (last = ''), 1200);
    },
  };
}
