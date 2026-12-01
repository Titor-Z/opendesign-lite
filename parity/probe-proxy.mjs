const idx = 'https://registry.npmmirror.com/-/binary/better-sqlite3/v12.10.0/';
(async()=>{
  const r = await fetch(idx);
  const list = await r.json();
  const win = list.filter(x=>x.name.includes('win32-x64'));
  console.log('win32-x64 共', win.length);
  for (const item of win) console.log(item.name, item.size);
})();
