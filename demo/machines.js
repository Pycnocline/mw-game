// 32 design units per cell. Front faces +Z. Static metalwork is cached by the
// scene. The moving pass reads presentation state only, never advances a batch.
function drawMachine(box, type, x, y, z, neighbors, state, animated) {
  const dark = '#192b38', frame = '#34495a', steel = '#708b98', silver = '#afc6c8'
  const ivory = '#f4ecd6', orange = '#ea5a23', gold = '#ffb62e', teal = '#159990'
  const v = (u, h, w, dx, dy, dz, color, glow = 0) =>
    box(x + u / 32, y + h / 32, z + w / 32, dx / 32, dy / 32, dz / 32, color, glow)
  const powered = !!state?.powered, active = !!state?.active
  const t = state?.time || 0
  const progress = Math.max(0, Math.min(1, state?.progress || 0))
  const lamp = powered ? '#6dffbf' : '#eb5832'
  const light = powered ? 0.88 : 0.34

  if (type === 'cable' || type === 'pipe') {
    const pipe = type === 'pipe'
    const hub = pipe ? 11 : 8, shaft = pipe ? 7 : 4.5
    const jacket = pipe ? '#bdd1d3' : '#ff8523'
    const band = pipe ? teal : dark
    const joined = neighbors || []
    if (!animated) {
      v(16, 16, 16, hub, hub, hub, frame)
      // A low saddle keeps horizontal sections grounded. Through-risers
      // occupy the same center line as the horizontal connectors.
      if (!joined[3]) {
        v(16, 6.25, 16, 4, 12, 4, steel)
        v(16, 1, 16, hub + 2, 2, hub + 2, frame)
      }
    }
    for (let face = 0; face < 6; face++) {
      const axis = face >> 1, sign = face % 2 ? -1 : 1
      const section = (offset, length, size, color, glow = 0) => {
        const c = 16 + sign * offset
        if (axis === 0) v(c, 16, 16, length, size, size, color, glow)
        if (axis === 1) v(16, c, 16, size, length, size, color, glow)
        if (axis === 2) v(16, 16, c, size, size, length, color, glow)
      }
      if (joined[face]) {
        if (animated) continue
        section(10, 12, shaft, jacket)
        section(7, 2.6, hub - 0.5, band)
      } else if (animated && face !== 3) {
        const live = pipe ? active : powered
        section(hub / 2 + 0.3, 0.7, shaft - 1, live ? '#70ffda' : jacket, live ? 0.85 : 0)
      }
    }
    return
  }

  // Shared cast feet and utility sockets on both sides.
  if (!animated) {
    for (const side of [-1, 1]) {
      v(16 + side * 10, 1, 16, 7, 2, 28, dark)
      v(16 + side * 10, 2, 16, 5.5, 1.5, 29, steel)
      if (type !== 'warehouse') {
        v(16 + side * 14, 16, 16, 3.5, 9, 9, frame)
        v(16 + side * 14.85, 16, 16, 2, 6, 6, silver)
        v(16 + side * 15.5, 16, 16, 1, 3.5, 3.5, dark)
      }
    }
    v(16, 3.5, 16, 30, 2.5, 30, frame)
  }

  if (type === 'generator') {
    if (animated) {
      // Stepped impeller blades follow a circular path inside the intake rim.
      for (let i = 0; i < 5; i++) {
        const angle = (powered ? t * 3.2 : 0) + i * Math.PI * 2 / 5
        for (let j = 0; j < 3; j++) {
          const a = angle + j * 0.19, r = 2.1 + j * 1.95
          v(13 + Math.cos(a) * r, 14 + Math.sin(a) * r, 29.1 - j * 0.14,
            2.5, 2.5, 1.1, [ivory, '#ffdc69', gold][j])
        }
      }
      v(26.5, 19, 28.4, 3, 2, 0.7, lamp, light)
      for (let i = 0; i < 3; i++) {
        const on = powered && (i < 2 || Math.sin(t * 4) > -0.35)
        v(26.5, 11 + i * 1.7, 28.3, 2.5, 1, 0.8, on ? '#9deca0' : steel, on ? 0.65 : 0)
      }
      return
    }
    // Two-piece yellow engine cowling, rear grille and raised exhaust.
    v(16, 14, 15, 27, 19.7, 24, '#d78b19')
    v(16, 14.5, 15, 28, 17, 23, gold)
    v(16, 24.5, 15.5, 29, 2.5, 25.4, dark)
    v(16, 26, 15.5, 28.5, 2, 24.5, '#ffcd42')
    v(12, 27.3, 15, 15, 1, 17, frame)
    for (let i = 0; i < 5; i++) v(12, 28, 9 + i * 3, 13.5, 0.8, 1.6, silver)
    v(25, 27.5, 9, 6, 1.5, 7, dark)
    v(25, 29.5, 9, 4, 4, 4, steel)
    v(25, 31, 9, 5, 1.4, 5, frame)
    v(25, 31.8, 9, 3, 0.4, 3, dark)
    v(24.5, 27.8, 22, 5, 1.8, 5, frame)
    v(24.5, 29, 22, 4, 1.1, 4, orange)
    v(16, 14, 2.6, 24, 16, 1.4, dark)
    for (let i = 0; i < 5; i++) v(16, 8.5 + i * 2.7, 1.7, 22, 1.3, 1.6, steel)
    for (const side of [-1, 1]) {
      for (const a of [7, 25]) v(16 + side * 14, 14.5, a, 2, 18, 2.5, ivory)
      for (let j = 0; j < 3; j++) v(16 + side * 14, 8 + j * 1.25, 16, 1, 0.7, 12, frame)
    }
    // The intake is built from staggered rows so the circular lip has no
    // overlapping front faces.
    for (let row = -2; row <= 2; row++) {
      const a = Math.abs(row)
      v(13, 14 + row * 4, 27.1, [20, 18, 12][a], 4, 1.7, frame)
      v(13, 14 + row * 3.4, 28, [17, 15, 10][a], 3.4, 0.8, dark)
    }
    v(13, 14, 29.7, 5, 5, 2.5, steel)
    v(13, 14, 31, 3, 3, 1.3, ivory)
    v(26.5, 15, 27.4, 5, 16, 1.5, frame)
    v(26.5, 12.8, 28, 3.5, 6, 0.8, dark)
    for (const a of [4, 22]) for (const b of [6, 22]) v(a, b, 27.7, 1.4, 1.4, 1.5, ivory)
    return
  }

  if (type === 'press') {
    if (animated) {
      // A paused batch holds the ram in its actual position in the cycle.
      const lift = 8 * Math.pow(Math.sin(progress * Math.PI), 4)
      v(16, 22 - lift / 2, 17, 5, 4 + lift, 5, silver)
      v(16, 20 - lift, 17, 13, 3, 12, frame)
      v(16, 18.5 - lift, 17, 12, 1.6, 11, silver)
      v(16, 20 - lift, 23, 9, 1.4, 0.5, gold)
      if (active || progress > 0) v(16, 9, 17, 9, 1.2, 8, '#ce8057')
      v(25.5, 25.5, 30.1, 4, 1.7, 0.8, lamp, light)
      return
    }
    // Open frame, twin guide rods and a heavy die above the striped apron.
    v(16, 5.7, 16, 29, 3.7, 27, orange)
    v(16, 7.6, 17, 15, 1.8, 14, steel)
    v(16, 5.7, 29.6, 20, 2.8, 0.7, dark)
    for (let i = 0; i < 5; i++) {
      v(7.8 + i * 4, 5.1, 30, 2.1, 1.3, 0.6, gold)
      v(8.7 + i * 4, 6.4, 30, 2.1, 1.3, 0.6, gold)
    }
    for (const side of [-1, 1]) {
      const u = 16 + side * 11
      v(u, 15, 15, 5, 19, 19, '#c94821')
      v(u, 15, 22, 5.5, 18, 6, orange)
      v(u, 15, 25.5, 3, 17, 2, dark)
      v(u, 15, 26.5, 1.8, 15, 2.8, silver)
      for (const h of [8.4, 22]) v(u, h, 25.6, 4.4, 2.6, 5, frame)
      v(u, 15, 5, 4, 18, 4, steel)
      for (const h of [10, 22]) {
        v(u, h, 3, 2, 2, 1.3, dark)
        v(16 + side * 14, h, 15, 1.5, 1.6, 16, gold)
      }
    }
    v(16, 25.5, 16, 30, 5.5, 27, orange)
    v(16, 28.4, 16, 29, 1.2, 26, '#ff8643')
    v(16, 29.5, 16, 13, 2, 13, frame)
    v(16, 31, 16, 10, 1.7, 10, silver)
    v(16, 25.5, 29.6, 27, 3, 0.8, dark)
    for (const u of [6, 9, 12, 15, 18]) v(u, 25.5, 30, 1.8, 1.6, 0.6, ivory)
    for (const u of [5, 27]) for (const w of [6, 26]) v(u, 29.5, w, 2, 1.2, 2, steel)
    return
  }

  if (type === 'assembler') {
    if (animated) {
      // Sliding pick head above the roller bed. Both axes are tied to the
      // workpiece phase, so changing the playback rate needs no extra timer.
      const phase = progress * Math.PI * 2
      const u = 16 - 6.2 * Math.cos(phase)
      const reach = 6 * Math.pow(Math.cos(phase), 6)
      v(u, 26, 16, 7, 6.7, 9, teal)
      v(u, 26, 20.8, 4, 4, 1.2, dark)
      v(u, 26, 21.6, 2, 2, 1, lamp, light)
      v(u, 21 - reach / 2, 17, 2.5, 4 + reach, 3, silver)
      v(u, 19 - reach, 17, 6.5, 2.6, 5, gold)
      for (const side of [-1, 1]) v(u + side * 2.5, 17.3 - reach, 17, 1.4, 2.8, 4, dark)
      if (active || progress > 0) {
        v(u, 10.3, 17, 4.2, 1.3, 4.2, '#df8742')
        v(u, 11, 17, 2, 1, 2, ivory)
      }
      for (let i = 0; i < 6; i++) {
        const on = progress * 6 > i
        v(7.5 + i * 2.6, 6.5, 30.3, 2, 1.6, 0.7, on ? '#4bf9d4' : steel, on ? 0.8 : 0)
      }
      return
    }
    v(16, 6, 16, 29, 5, 27, teal)
    v(16, 6.5, 29.5, 23, 3.2, 1, dark)
    v(25, 6.5, 30.2, 3, 1.6, 1, gold)
    v(16, 8.5, 17, 26, 1.5, 15, dark)
    for (let i = 0; i < 8; i++) v(5.5 + i * 3, 9, 17, 2, 1.5, 13.5, silver)
    v(16, 9, 26, 27, 2.4, 3.5, ivory)
    v(16, 14, 6.15, 26.8, 11.8, 7, frame)
    v(16, 15, 2.5, 25, 8, 1, teal)
    for (let j = 0; j < 3; j++) v(18, 12.5 + j * 2.3, 1.7, 15, 1, 1.3, dark)
    for (const side of [-1, 1]) {
      const u = 16 + side * 11
      v(u, 19, 7, 5, 22, 7, ivory)
      v(u, 16, 14, 4.5, 8, 12, steel)
      v(u, 26, 12, 5.5, 6, 16.4, teal)
      v(u, 30, 6.5, 4.2, 2.5, 5, frame)
      v(u, 26, 20, 4, 4, 2, ivory)
      v(u, 26, 21.2, 2, 2, 1, steel)
    }
    v(16, 26, 16, 20, 4, 5, silver)
    v(16, 26, 18.6, 19.8, 1.5, 0.6, dark)
    v(16, 20, 6.5, 16, 2, 6.5, teal)
    return
  }

  if (type === 'warehouse') {
    if (animated) {
      v(16, 16, 30.6, 5, 1.5, 0.8, active ? '#88ffcc' : gold, active ? 0.75 : 0)
      return
    }
    // Slatted freight case. Contrasting steel straps wrap over the lid.
    v(16, 16.5, 16, 26, 24, 26, '#7f482e')
    const boards = ['#c37e43', '#e1a359', '#d3914c', '#ebb467', '#cd8545']
    for (let i = 0; i < boards.length; i++) {
      v(16, 7 + i * 4.6, 16, 27, 4.25, 27, boards[i])
      v(6.4 + i * 4.8, 28.7, 16, 4.55, 1, 24, boards[i])
    }
    for (const h of [5.5, 27.5]) v(16, h, 16, 29.5, 2.7, 29.5, frame)
    for (const side of [-1, 1]) {
      const u = 16 + side * 10
      v(u, 17, 16, 3.4, 25.8, 29.2, steel)
      v(u, 30, 16, 3.6, 1.8, 29, silver)
      v(16 + side * 13.85, 16, 16, 4, 8, 9, frame)
      v(16 + side * 15.3, 16, 16, 1.4, 3, 6, dark)
      for (const w of [2, 30]) {
        for (const h of [6, 27]) {
          v(u, h, w, 4.5, 4, 2.3, dark)
          v(u, h, w + (w - 16) / 21, 1.8, 1.8, 1.6, silver)
        }
      }
    }
    v(16, 16, 29.7, 10, 7, 1, ivory)
    v(16, 16, 30.2, 7, 3, 0.6, frame)
    v(16, 16, 2, 10, 4, 2, '#ffe2a1')
    v(16, 16, 1, 6, 1.5, 0.6, '#8d552d')
  }
}
