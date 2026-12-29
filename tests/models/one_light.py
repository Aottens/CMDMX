"""Trial model of ENG-28..33 (specs/modules/engine-merge.md): the light of one lamp under looks of several priorities.
  python3 tests/models/one_light.py                       the cases by hand
  python3 tests/models/one_light.py all 2000 - 4          random shows: plain|chase|list|fader|flash|all, how many, fault, looks
  python3 tests/models/one_light.py full 500 [fault]      looks at full over a look at full that stays
  python3 tests/models/one_light.py same 1500             one priority against the merge before ENG-28
Built-in faults, to see that the checks catch them: hold (no fade of the cover), full (letting go from the full level), glow (light let go
comes back), bare (a look that fires does not take the cover of its priority over), dip (a look let go under another covers for more than it counts)."""
import random, sys
T = .025  # a tick

class Look:
    def __init__(s, prio, level, fade_in, release, chase=None):
        s.p, s.lv, s.fin, s.rel, s.ch = prio, level, fade_in, release, chase
        s.on = None; s.f = 1.; s.flash = False; s.list = s.by_flash = False
    def start(s, t, level, fade, l0, k0): s.on = t; s.lv = level; s.d = fade; s.l0 = l0; s.k0 = k0
    def path(s, t):
        """Level and cover before the fader: both run with the fade that brings the value in."""
        if s.on is None: return (0., 0.)
        p = 1. if s.d <= 0 else min(1, max(0, (t - s.on) / s.d))
        return s.l0 + (s.lv - s.l0) * p, s.k0 + (1 - s.k0) * p
    def item(s, t):
        lv, k = s.path(t); f = s.f
        if s.flash: lv, k, f = (lv, k, 1.) if s.list else (s.lv, 1., 1.)  # a list's fades run on (CUE-15)
        return lv * f * (1. if s.ch is None or int(t / s.ch) % 2 == 0 else 0.), k * f

class Closing:
    """A look let go: its fader goes down by itself. `under`: how far what was let go with it, or while it fell, covered it."""
    def __init__(s, l, t): s.p = l.p; s.a, s.k = l.item(t); s.t, s.d = t, l.rel; s.under = 0.
    def item(s, t): q = max(0, 1 - (t - s.t) / s.d) if s.d > 0 else 0.; return s.a * q, s.k * q

class Lamp:
    def __init__(s, looks, bug=None): s.l = looks; s.c = []; s.bug = bug; s.swop = None; s.P = sorted({l.p for l in looks}, reverse=True)
    def parts(s, t, swop=True):
        """Per priority from the highest: (priority, cover of all above it, its widest cover, standing, closing, cover of the
        closing ones above it)."""
        over, fell, out = 0., 0., []
        for p in s.P:
            st = [l.item(t) for l in s.l if l.p == p and (l.on is not None or l.flash) and (s.swop is None or not swop or l is s.swop)]
            cl = [(c, c.item(t)) for c in s.c if c.p == p and (s.swop is None or not swop)]
            # a look let go covers in the same measure as it still counts: what it lost to what went with it, that one gives
            part = lambda c: 1. if s.bug == 'dip' or over > 1 - 1e-9 else min(1., (1 - c.under) / (1 - over))
            k = max([x[1] * part(c) for c, x in cl], default=0.); w = max([x[1] for x in st] + [k], default=0.)
            if s.bug == 'hold' and st: w = 1.
            out.append((p, over, w, st, cl, fell)); over = 1 - (1 - over) * (1 - w); fell = 1 - (1 - fell) * (1 - k)
        return out
    def value(s, t):
        """Each priority gives its highest level, for as far as nothing above covers it."""
        return sum(max([a * (1 - over) for a, _ in st] + [a * (1 - max(over, c.under)) for c, (a, _) in cl], default=0.)
                   for p, over, w, st, cl, _ in s.parts(t))
    def fire(s, l, t):
        k0 = 0. if s.bug == 'bare' else next(x[2] for x in s.parts(t, False) if x[0] == l.p)
        l.start(t, l.full, l.fin, 0., k0)
    def go(s, l, t, level, fade): a, k = l.path(t); l.start(t, level, fade, a, k)
    def release(s, ls, t):
        for l in ls:
            c = Closing(l, t); l.on = None; l.flash = False
            if s.swop is l: s.swop = None
            if s.bug == 'full': c.a = l.lv
            s.c.append(c)
        s.c = [c for c in s.c if t < c.t + c.d]
        for p, _, _, _, cl, fell in s.parts(t, False):
            for c, _ in cl: c.under = 0. if s.bug == 'glow' else max(c.under, fell)

def play(looks, ev, at, bug=None):
    lamp = Lamp(looks, bug); ev = sorted(ev, key=lambda e: e[0]); i = k = 0; out = []
    for l in looks: l.full = l.lv
    for a in at:
        while k * T <= a + 1e-9:
            t = k * T; k += 1
            while i < len(ev) and ev[i][0] <= t + 1e-9:
                _, c, *x = ev[i]; i += 1
                if c == 'on': lamp.fire(looks[x[0]], t)
                elif c == 'off': lamp.release([looks[j] for j in x], t)
                elif c == 'go': lamp.go(looks[x[0]], t, x[1], x[2])
                elif c == 'flash': looks[x[0]].flash = x[1]
                else: looks[x[0]].f = x[1]
            v = lamp.value(t)
        out.append(round(100 * v))
    return out

def run(mode, n_runs, bug, count, prios=(0, 1, 2, 3, 4)):
    steps = dark = lighter = late = wrong = 0; worst = 0.; ex = ''
    for n in range(n_runs):
        r = random.Random(n * 7 + count); q = lambda a, b: round(r.uniform(a, b) / T) * T; looks = []; has = lambda m: mode in (m, 'all')
        for i in range(count):
            l = Look(r.choice(prios), r.choice([0, .3, .5, .8, 1.]), r.choice([1, 2, 4]), r.choice([1, 2, 4]), r.choice([.25, .5]) if has('chase') and i == 0 else None)
            l.full = l.lv; l.list = has('list') and r.random() < .6; looks.append(l)
        ev = []
        for i in range(count):
            t = q(.1, 4)
            for _ in range(r.choice([1, 1, 2])):
                b = t + q(.05, 6); ev += [(t, 'on', i), (b, 'off', i)]
                if looks[i].list: ev += [(q(t + T, b), 'go', i, r.choice([0, .4, 1.]), r.choice([1, 2])) for _ in range(2) if b > t + 2 * T]
                t = b + q(.025, 3)
            if has('fader'): ev += [(q(0, 9), 'f', i, r.random()) for _ in range(3)]
        if has('flash'):
            a = q(.5, 6); j = r.randrange(count); ev += [(a, 'fl', j, r.random() < .4), (a + q(.1, 1.5), 'un', j)]
        ev.sort(key=lambda e: (e[0], e[1])); lamp = Lamp(looks, bug); goal = [1.] * count
        i = k = 0; last = 0.; end = ev[-1][0] + 9; off = max(e[0] for e in ev if e[1] == 'off')
        while k * T <= end:
            t = k * T; k += 1; cut = False
            while i < len(ev) and ev[i][0] <= t + 1e-9:
                e = ev[i]; i += 1; l = looks[e[2]]
                if e[1] == 'on':
                    if l.on is None: lamp.fire(l, t)
                    l.by_flash = False
                elif e[1] == 'off':
                    if l.on is not None: cut = cut or l is lamp.swop; lamp.release([l], t)
                elif e[1] == 'go': 
                    if l.on is not None: lamp.go(l, t, e[3], e[4])
                elif e[1] == 'f': goal[e[2]] = e[3]
                elif e[1] == 'fl':  # it fires a look that is off, and ends it when let go
                    if l.on is None: lamp.fire(l, t); l.by_flash = True
                    l.flash = True; lamp.swop = l if e[3] else None; cut = True
                elif l.flash:
                    l.flash = False; lamp.swop = None; cut = True
                    if l.by_flash: l.on = None
            for j, l in enumerate(looks): l.f += max(-T, min(T, goal[j] - l.f))  # a hand: full travel in 1 s
            if looks[0].ch and int(t / looks[0].ch) != int((t - T) / looks[0].ch): cut = True
            v = lamp.value(t); d = abs(v - last)
            if not cut:
                if d > worst: worst = d; ex = f'run {n} t {t:.3f} {last:.2f}>{v:.2f}'
                steps += d > 24 / 255
                lighter += t > off + T and v > last + 1e-6 and not any(l.flash for l in looks)
            wrong += v > 1 + 1e-6 or v < -1e-6
            for p, over, w, st, cl, _ in lamp.parts(t):
                if over > 1e-9: break
                if any(x[1] >= 1 for x in st):  # fully in, nothing over it: its level shows, and only this priority does
                    a = max(x[0] for x in st); b = max([a] + [x[0] for _, x in cl]); late += v < a - 1e-6 or v > b + 1e-6
                    break
            last = v
        dark += last > 1e-6
    bad = steps + lighter + late + wrong + dark
    print(f"{'ok  ' if not bad else 'FAIL'} {mode:5} looks {count} fault {bug}: {n_runs} shows, steps {steps}, largest {worst*255:.1f} DMX ({ex}), lighter after the last release {lighter}, fully in but not its level {late}, outside 0-1 {wrong}, not dark at the end {dark}", flush=True)

def same(n_runs):
    worst = 0.
    for n in range(n_runs):
        r = random.Random(n); q = lambda a, b: round(r.uniform(a, b) / T) * T
        ls = [Look(1, r.random(), r.choice([0, 1, 2, 4]), r.choice([1, 2, 4])) for _ in range(4)]; ev = []; falls = []; i = 0
        for j, l in enumerate(ls): l.full = l.lv; t = q(0, 3); ev += [(t, 1, j), (t + q(.1, 5), 0, j)]
        ev.sort(); lamp = Lamp(ls)
        for k in range(480):
            t = k * T
            while i < len(ev) and ev[i][0] <= t + 1e-9:
                _, on, j = ev[i]; i += 1
                if on: lamp.fire(ls[j], t)
                else: falls.append((ls[j].item(t)[0], t, ls[j].rel)); lamp.release([ls[j]], t)
            now = max([l.item(t)[0] for l in ls] + [a * (1 - (t - s) / d) for a, s, d in falls if t < s + d])
            worst = max(worst, abs(now - lamp.value(t)))
    print(f'{n_runs} shows of 4 looks of one priority against the merge before ENG-28: largest difference {worst}')

def full(n_runs, bug=None):
    """Every look at full, each of a priority of its own, over a Low look at full that stays: the light stays full."""
    low = 1.
    for n in range(n_runs):
        r = random.Random(n); q = lambda a, b: round(r.uniform(a, b) / T) * T; ls = [Look(-1, 1., 0, 1)]; ev = [(0., 'on', 0)]
        for i, p in enumerate(r.sample(range(5), 4), 1):
            ls.append(Look(p, 1., r.choice([1, 2, 4]), r.choice([1, 2, 4]))); t = q(.1, 4)
            ev += [(t, 'on', i), (t + q(.05, 6), 'off', i), (q(0, 9), 'f', i, r.random())]
        low = min([low] + [x / 100 for x in play(ls, ev, [k * T for k in range(600)], bug)])
    print(f"{'ok  ' if low > .99 else 'FAIL'} full fault {bug}: {n_runs} shows, lowest light {low}")

if __name__ == '__main__':
    a = sys.argv; L = Look
    if len(a) > 2 and a[1] == 'same': same(int(a[2]))
    elif len(a) > 2 and a[1] == 'full': full(int(a[2]), a[3] if len(a) > 3 else None)
    elif len(a) > 1: run(a[1], int(a[2]), None if a[3] == '-' else a[3], int(a[4]))
    else:
        for title, looks, ev, at in [
            ('High 0 % in over 4 s, above 100 %', [L(1, 1, 0, 2), L(2, 0, 4, 2)], [(0, 'on', 0), (1, 'on', 1)], [1, 2, 3, 4, 5]),
            ('High 20 % in over 4 s, above 100 %', [L(1, 1, 0, 2), L(2, .2, 4, 2)], [(0, 'on', 0), (0, 'on', 1)], [0, 1, 2, 3, 4]),
            ('High 100 % let go over 2 s, above 100 %', [L(1, 1, 0, 2), L(2, 1, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'off', 1)], [1, 1.5, 2, 3]),
            ('both let go at once', [L(1, 1, 0, 2), L(2, 1, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'off', 0, 1)], [1, 1.5, 2, 2.5, 3]),
            ('High and Normal 100 % let go at once, above a Low 50 %', [L(0, .5, 0, 2), L(1, 1, 0, 2), L(2, 1, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (0, 'on', 2), (1, 'off', 1, 2)], [1, 1.5, 2, 2.5, 3]),
            ('High 0 % and Low 100 % let go at once', [L(1, 1, 0, 2), L(2, 0, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'off', 0, 1)], [1, 1.5, 2, 2.5, 3]),
            ('High 100 % let go, Normal 50 % 1 s later', [L(1, .5, 0, 2), L(2, 1, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'off', 1), (2, 'off', 0)], [1, 2, 3, 4]),
            ('fader of High 100 % above 100 %', [L(1, 1, 0, 2), L(2, 1, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'f', 1, .5), (2, 'f', 1, 0)], [.5, 1, 2]),
            ('fader of High 20 % above 100 %', [L(1, 1, 0, 2), L(2, .2, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'f', 1, .5), (2, 'f', 1, 0)], [.5, 1, 2]),
            ('High to High, 0 % to 0 %, above 100 %', [L(1, 1, 0, 2), L(2, 0, 0, 1), L(2, 0, 4, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'on', 2), (1, 'off', 1)], [1, 1.5, 2, 3, 5]),
            ('list: Q1 in over 10 s, after 1 s Go to 0 % in 0 s', [L(1, 1, 0, 2), L(2, .5, 10, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'go', 1, 0, 0)], [.975, 1, 2]),
            ('High at fader 0 let go, above 100 %', [L(1, 1, 0, 2), L(2, 0, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (0, 'f', 1, 0), (1, 'off', 1)], [.5, 1, 2]),
            ('hand 0 % cleared over 2 s, above 100 %', [L(1, 1, 0, 2), L(3, 0, 0, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'off', 1)], [1, 1.5, 2, 3]),
            ('High let go over 10 s, a new Normal look in 0 s', [L(1, 1, 0, 2), L(2, 0, 0, 10)], [(0, 'on', 1), (1, 'off', 1), (1, 'on', 0)], [1, 2, 6, 11]),
        ]: print(f'{title}: at {at} s -> {play(looks, ev, at)} %')
        print('two dark High looks change over, fault bare:', play([L(1, 1, 0, 2), L(2, 0, 0, 1), L(2, 0, 4, 2)], [(0, 'on', 0), (0, 'on', 1), (1, 'on', 2), (1, 'off', 1)], [1, 1.5, 2, 3, 5], 'bare'))
