// Det ene stedet som kaller fetch. Adressene er relative uten skråstrek foran.

export class ApiFeil extends Error {
  status: number

  constructor(melding: string, status: number) {
    super(melding)
    this.name = 'ApiFeil'
    this.status = status
  }
}

export const UTLOGGET = 'bitvordr:utlogget'

async function kall<T>(metode: 'GET' | 'POST', sti: string, kropp?: unknown): Promise<T> {
  const init: RequestInit = { method: metode, credentials: 'same-origin', cache: 'no-store' }
  if (metode === 'POST') {
    init.headers = { 'X-Bitvordr': '1', 'Content-Type': 'application/json' }
    init.body = JSON.stringify(kropp ?? {})
  }

  let svar: Response
  try {
    svar = await fetch(sti, init)
  } catch {
    throw new ApiFeil('Bitvordr svarer ikke.', 0)
  }

  let data: unknown = null
  try {
    data = await svar.json()
  } catch {
    data = null
  }

  if (!svar.ok) {
    // Økten er over (utlogget, sperret eller utløpt). Flaten henter api/meg på nytt.
    if (svar.status === 401) window.dispatchEvent(new Event(UTLOGGET))
    const feil = (data as { feil?: unknown } | null)?.feil
    throw new ApiFeil(typeof feil === 'string' ? feil : `Noe gikk galt (${svar.status}).`, svar.status)
  }
  return data as T
}

export const api = {
  hent: <T>(sti: string) => kall<T>('GET', sti),
  post: <T>(sti: string, kropp?: unknown) => kall<T>('POST', sti, kropp),
}
