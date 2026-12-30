// Disposable, opt-in guest estimates. No gameplay or session identifier.
export const retention = 30 * 86400_000;
const stages = ['load', 'shop', 'buy', 'battle'];

export class Counts {
  visitors = new Map();
  totals = [0, 0, 0, 0];

  expire(now = Date.now()) {
    for (const [id, visitor] of this.visitors) {
      if (now >= visitor.until) this.visitors.delete(id);
    }
  }

  record(event, now = Date.now()) {
    this.expire(now);
    if (!event || typeof event !== 'object' || Array.isArray(event)) return false;
    const {id, stage} = event;
    if (Object.keys(event).length !== 2 || typeof id !== 'string' ||
        !/^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/.test(id) || !stages.includes(stage)) return false;
    if (stage === 'load' && !this.visitors.has(id)) {
      this.visitors.set(id, {until: now + retention, next: 0});
    }
    const visitor = this.visitors.get(id);
    const i = stages.indexOf(stage);
    if (!visitor || i > visitor.next) return false;
    if (i === visitor.next) {
      this.totals[i]++;
      visitor.next++;
    }
    return true;
  }

  report() {
    return Object.fromEntries(stages.map((s, i) => [
      s, {count: this.totals[i], denominator: this.totals[Math.max(0, i - 1)]}
    ]));
  }
}
