import { describe, expect, it } from 'vitest'
import { alleNavn, antall, erLedd, forhandsvis, grupper, makker, mangler, navn, PAR, TYPEINFO } from './navn'
import type { Par } from './typer'

const side = { opprettet: '2026-12-11T12:00:00Z', versjoner: 1 }

const par: Par[] = [
  { consumer: 'web-gateway', service: 'tailscale', lesbar_type: 'TOKEN-NAME', hemmelig_type: 'TOKEN-VALUE', lesbar: null, hemmelig: side },
  { consumer: 'kontakter', service: 'postgres-raven', lesbar_type: 'USER', hemmelig_type: 'PASS', lesbar: { ...side, verdi: 'kontakter' }, hemmelig: side },
  { consumer: 'kontakter', service: 'tailscale', lesbar_type: 'API-KEY', hemmelig_type: 'API-SECRET', lesbar: { ...side, verdi: 'k' }, hemmelig: null },
]

describe('navn', () => {
  it('bygger navnet også før feltene er fylt ut', () => {
    expect(navn('web-gateway', 'tailscale', 'TOKEN-VALUE')).toBe('web-gateway/tailscale/TOKEN-VALUE')
    expect(navn('', '', 'USER')).toBe('<consumer>/<service>/USER')
  })

  it('viser eksempelverdiene i navnet til feltene er fylt ut', () => {
    expect(forhandsvis('', '', 'TOKEN-VALUE').map((l) => l.tekst).join('/')).toBe('kontakter/postgres-raven/TOKEN-VALUE')
    expect(forhandsvis('', '', 'USER').map((l) => l.eksempel)).toEqual([true, true, false])
    expect(forhandsvis('nokkel', '', 'USER').map((l) => l.eksempel)).toEqual([false, true, false])
  })

  it('beskriver alle fem parene', () => {
    for (const [l, h] of PAR) {
      expect(TYPEINFO[l].beskrivelse).toContain(l)
      expect(TYPEINFO[l].beskrivelse).toContain(h)
    }
  })

  it('kjenner parene', () => {
    expect(makker('USER')).toBe('PASS')
    expect(makker('KEY-NAME')).toBe('KEY-FILE')
    expect(makker('PASS')).toBe('')
  })

  it('godtar bare små bokstaver, tall og enkle bindestreker', () => {
    expect(erLedd('postgres-raven')).toBe(true)
    expect(erLedd('Postgres')).toBe(false)
    expect(erLedd('drengr-')).toBe(false)
    expect(erLedd('a_b')).toBe(false)
    expect(erLedd('')).toBe(false)
  })

  it('finner siden som mangler', () => {
    expect(mangler(par[0])).toBe('TOKEN-NAME')
    expect(mangler(par[1])).toBeNull()
    expect(mangler(par[2])).toBe('API-SECRET')
  })

  it('bøyer antall', () => {
    expect(antall(1, 'tjeneste', 'tjenester')).toBe('1 tjeneste')
    expect(antall(0, 'drengr', 'drengir')).toBe('0 drengir')
  })

  it('grupperer og lister navn sortert', () => {
    expect(grupper(par, 'consumer').map(([k, l]) => [k, l.length])).toEqual([['kontakter', 2], ['web-gateway', 1]])
    expect(grupper(par, 'service').map(([k]) => k)).toEqual(['postgres-raven', 'tailscale'])
    expect(alleNavn(par)).toEqual([
      'kontakter/postgres-raven/PASS',
      'kontakter/postgres-raven/USER',
      'kontakter/tailscale/API-KEY',
      'web-gateway/tailscale/TOKEN-VALUE',
    ])
  })
})
