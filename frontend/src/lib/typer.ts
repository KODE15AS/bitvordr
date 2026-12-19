// 'web' er den åpne siden, der skriving krever innlogging. 'full' er prøveutgaven.
export type Modus = { modus: 'web' | 'full'; lager: string; koblet: boolean }

/** Svaret fra api/meg: hvem siden ser deg som. */
export type Meg = { innlogget: boolean; navn: string; har_rettighet: boolean; passkey: boolean; kan_skrive: boolean }

export type Side = { verdi?: string; opprettet: string; versjoner: number }

export type Par = {
  consumer: string
  service: string
  lesbar_type: string
  hemmelig_type: string
  lesbar: Side | null
  hemmelig: Side | null
  leveringer: Levering[]
  /** Fra registeret. `til` er drengene en delt hemmelighet skal til. */
  beskrivelse?: { formal: string; til?: string[] } | null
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
