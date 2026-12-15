// The licences' route through `api/` (P4.11c′): asked at its address, read whole, and refused
// when the answer isn't the licences, or in the server's words.
import { describe, expect, it } from 'vitest'
import { answering, failure } from '../../test/fetch'
import { licences, readLicences } from './about'

const answer = {
  crates: [
    { name: 'serde', version: '1.0.229', licence: 'MIT OR Apache-2.0' },
    { name: 'odd', version: '0.1.0', licence: null },
  ],
  packages: [{ name: 'vue', version: '3.5.13', licence: 'MIT' }],
  packages_unread: null,
  notices: '# Third-party notices\n',
}

describe('the licences', () => {
  it('are asked at their address, and read whole', async () => {
    const { api, asked } = answering(() => ({
      status: 200,
      type: 'application/json',
      body: answer,
    }))
    expect(await licences(api)).toEqual({
      crates: answer.crates,
      packages: answer.packages,
      packagesUnread: undefined,
      notices: '# Third-party notices\n',
    })
    expect(new URL(asked[0]!.url).pathname).toBe('/api/v1/about/licences')
  })

  it("say why the app's packages aren't listed, and a licence not given is none", () => {
    const read = readLicences({
      ...answer,
      crates: [{ name: 'a', version: '1' }],
      packages: [],
      packages_unread: 'the server serves no app',
    })
    expect(read.crates).toEqual([{ name: 'a', version: '1', licence: null }])
    expect(read.packagesUnread).toBe('the server serves no app')
  })

  it("are refused when the answer isn't them", () => {
    const refused = (body: unknown) => () => readLicences(body)
    expect(refused(null)).toThrow('not the licences: not an object')
    expect(refused('the licences')).toThrow('not the licences: not an object')
    expect(refused([])).toThrow('not the licences: no notices')
    expect(refused({ ...answer, notices: 3 })).toThrow('not the licences: no notices')
    expect(refused({ ...answer, crates: undefined })).toThrow('not the licences: no crates')
    expect(refused({ ...answer, packages: {} })).toThrow('not the licences: no packages')
    expect(refused({ ...answer, crates: [{ name: 'a' }] })).toThrow(
      'not the licences: a part of crates unnamed',
    )
    expect(refused({ ...answer, packages: [null] })).toThrow(
      'not the licences: a part of packages unnamed',
    )
    expect(refused({ ...answer, packages: [{ version: '1' }] })).toThrow(
      'not the licences: a part of packages unnamed',
    )
  })

  it("are refused in the server's words", async () => {
    const { api } = answering(() => ({ status: 500, type: 'text/plain', body: 'it broke' }))
    const error = await failure(licences(api))
    expect(error.message).toBe('it broke')
  })
})
