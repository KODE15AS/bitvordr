// Navnestandarden <consumer>/<service>/<TYPE>. Fasit er src/navn.rs.

import type { Par } from './typer'

export const PAR: ReadonlyArray<readonly [string, string]> = [
  ['USER', 'PASS'],
  ['API-KEY', 'API-SECRET'],
  ['TOKEN-NAME', 'TOKEN-VALUE'],
  ['SECRET-NAME', 'SECRET-VALUE'],
  ['KEY-NAME', 'KEY-FILE'],
]

export function makker(lesbar: string): string {
  return PAR.find(([l]) => l === lesbar)?.[1] ?? ''
}

export function erLedd(s: string): boolean {
  return /^[a-z0-9]+(-[a-z0-9]+)*$/.test(s) && s.length <= 60
}

export function navn(consumer: string, service: string, typ: string): string {
  return `${consumer || '<consumer>'}/${service || '<service>'}/${typ}`
}

/** Hvilken side av paret som mangler, eller null når paret er helt. */
export function mangler(p: Par): string | null {
  if (!p.lesbar) return p.lesbar_type
  if (!p.hemmelig) return p.hemmelig_type
  return null
}

export function grupper(par: Par[], nøkkel: 'consumer' | 'service'): [string, Par[]][] {
  const m = new Map<string, Par[]>()
  for (const p of par) {
    const k = p[nøkkel]
    m.set(k, [...(m.get(k) ?? []), p])
  }
  return [...m.entries()].sort(([a], [b]) => a.localeCompare(b, 'nb'))
}

export function alleNavn(par: Par[]): string[] {
  return par
    .flatMap((p) => [
      p.lesbar ? `${p.consumer}/${p.service}/${p.lesbar_type}` : null,
      p.hemmelig ? `${p.consumer}/${p.service}/${p.hemmelig_type}` : null,
    ])
    .filter((n): n is string => n !== null)
    .sort((a, b) => a.localeCompare(b, 'nb'))
}

export function antall(n: number, entall: string, flertall: string): string {
  return `${n} ${n === 1 ? entall : flertall}`
}

export function dato(iso: string): string {
  const d = new Date(iso)
  return d.toLocaleDateString('nb-NO', { day: 'numeric', month: 'short', year: 'numeric' })
}
