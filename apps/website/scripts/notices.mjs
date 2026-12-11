import { readFile, writeFile } from 'node:fs/promises'

const packages = ['react', 'react-dom', 'scheduler', '@noble/hashes', 'mediabunny']
const notices = []
for (const name of packages) {
  const root = new URL('../node_modules/' + name + '/', import.meta.url)
  const metadata = JSON.parse(await readFile(new URL('package.json', root), 'utf8'))
  const license = await readFile(new URL('LICENSE', root), 'utf8')
  notices.push(name + ' ' + metadata.version + '\n' + license.trim())
}
await writeFile(new URL('../public/THIRD-PARTY.txt', import.meta.url), notices.join('\n\n') + '\n\nMediabunny unmodified source is available at https://registry.npmjs.org/mediabunny/-/mediabunny-1.66.6.tgz (MPL-2.0).' + '\n')
