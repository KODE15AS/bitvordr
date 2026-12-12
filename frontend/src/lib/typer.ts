export type Modus = { modus: 'les' | 'full'; lager: string; koblet: boolean; full_url: string | null }

export type Side = { verdi?: string; opprettet: string; versjoner: number }

export type Par = {
  consumer: string
  service: string
  lesbar_type: string
  hemmelig_type: string
  lesbar: Side | null
  hemmelig: Side | null
  leveringer: Levering[]
}

export type Levering = {
  til: string
  tilstand: 'levert' | 'i_ko' | 'feilet'
  tid: string | null
  gjeldende: boolean
  melding?: string
}

export type Oversikt = { par: Par[]; utenfor_standard: number }

export type Gruppe = { navn: string; medlemmer: string[] }

export type Struktur = { drengir: Gruppe[]; tjenester: Gruppe[]; navn: string[] }

export type Lagret = { lagret: string[]; generert: boolean }
