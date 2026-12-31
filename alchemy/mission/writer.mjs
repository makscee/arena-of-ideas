// One private SQLite database per disposable rehearsal, no database listener.
import {parentPort,workerData} from 'node:worker_threads';
import {DatabaseSync,constants as c} from 'node:sqlite';
import {retention} from './counts.mjs';

const db = new DatabaseSync(workerData.file ?? ':memory:');
const {source,build,season} = workerData;
db.exec(`
  PRAGMA secure_delete=ON;
  CREATE TABLE events(
    seq INTEGER PRIMARY KEY, source TEXT, build TEXT, season TEXT,
    at INTEGER, person TEXT, run TEXT, visit TEXT, kind TEXT, floor INTEGER, data TEXT
  );
  CREATE INDEX expiry ON events(at);
  CREATE INDEX timeline ON events(person,seq);
  CREATE TABLE totals(source TEXT, build TEXT, season TEXT, metric TEXT, n INTEGER,
    PRIMARY KEY(source,build,season,metric)) WITHOUT ROWID;
`);
const add = db.prepare('INSERT INTO events VALUES(NULL,?,?,?,?,?,?,?,?,?,?)');
const count = db.prepare(`INSERT INTO totals VALUES(?,?,?,?,1)
  ON CONFLICT DO UPDATE SET n=n+1`);
const purge = db.prepare('DELETE FROM events WHERE at<=?');
const reads = new Set([c.SQLITE_SELECT,c.SQLITE_READ,c.SQLITE_FUNCTION,c.SQLITE_RECURSIVE]);
function query(sql, params) {
  // No ATTACH, PRAGMA, extensions or writes. These connections never contain
  // a game profile, recovery secret or public replay key.
  db.setAuthorizer(code => reads.has(code) ? c.SQLITE_OK : c.SQLITE_DENY);
  try {
    return db.prepare(sql).all(...params);
  } finally { db.setAuthorizer(null); }
}

parentPort.on('message', ({event,id,sql,params,now}) => {
  try {
    if (event) {
      const {at,person,run,visit,kind,floor,data} = event;
      const start = performance.now();
      db.exec('BEGIN');
      add.run(source,build,season,at,person,run,visit,kind,floor,JSON.stringify(data));
      count.run(source,build,season,kind);
      if (data.fight) {
        count.run(source,build,season,'winner/'+data.fight.winner);
        for (const hero of new Set(data.fight.a.flatMap(u => u[0]))) {
          count.run(source,build,season,'fielded/'+hero);
          if (data.fight.winner === 'A') count.run(source,build,season,'won/'+hero);
        }
      }
      db.exec('COMMIT');
      parentPort.postMessage({writeMs:performance.now()-start});
    } else {
      purge.run(now-retention);
      if (id) {
        const bytes = db.prepare('PRAGMA page_count').get().page_count *
          db.prepare('PRAGMA page_size').get().page_size;
        parentPort.postMessage({id,bytes,rows:query(sql,params)});
      }
    }
  } catch (error) {
    if (db.isTransaction) db.exec('ROLLBACK');
    if (id || event) parentPort.postMessage({id,error:error.message});
  }
});
