export function createLabWorker() {
  return new Worker(new URL('./lab.worker.mjs', import.meta.url), {type: 'module'})
}
