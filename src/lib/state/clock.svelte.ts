import { ago } from '$lib/format';

class Clock {
  now = $state(Date.now());
  ago = (t: number) => ago(t, this.now);
}

export const clock = new Clock();
