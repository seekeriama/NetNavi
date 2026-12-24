/** Lưu file VRM người dùng chọn trong IndexedDB của ứng dụng. */
function run<T>(mode: IDBTransactionMode, work: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open('netnavi', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('looks');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const tx = open.result.transaction('looks', mode);
      const request = work(tx.objectStore('looks'));
      tx.oncomplete = () => { open.result.close(); resolve(request.result); };
      tx.onerror = tx.onabort = () => { open.result.close(); reject(tx.error); };
    };
  });
}

export const savedLook = () => run<ArrayBuffer | undefined>('readonly', (s) => s.get('vrm'));
export const saveLook = (data: ArrayBuffer) => run('readwrite', (s) => s.put(data, 'vrm'));
export const clearLook = () => run('readwrite', (s) => s.delete('vrm'));
