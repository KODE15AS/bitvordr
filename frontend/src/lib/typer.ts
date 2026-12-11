export type Modus = { modus: 'les' | 'full'; lager: string; koblet: boolean }

export type Side = { verdi?: string; opprettet: string; versjoner: number }

export type Par = {
  consumer: string
  service: string
  lesbar_type: string
  hemmelig_type: string
  lesbar: Side | null
  hemmelig: Side | null
}

export type Oversikt = { par: Par[]; utenfor_standard: number }

export type Gruppe = { navn: string; medlemmer: string[] }

export type Struktur = { drengir: Gruppe[]; tjenester: Gruppe[] }

export type Lagret = { lagret: string[]; generert: boolean }
