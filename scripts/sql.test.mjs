// Tests of the SQL formatter of the text comparator (src/domain/compare/model/sql.ts, guidelines
// 9.29). Run by `npm test`: Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { formatSql, looksLikeSql, tokens } from '../src/domain/compare/model/sql.ts';

/** The text formatted; the test fails when it cannot be. */
const format = (text) => {
  const done = formatSql(text);
  assert.ok(done.ok, done.ok ? '' : done.message);
  return done.text;
};
const lines = (...rows) => rows.join('\n');
/** The tokens of a text, their kinds and their texts, the spaces between them left out. */
const shape = (text) => tokens(text).map((t) => `${t.kind}:${t.text}`);

test('each clause starts its line, its items two spaces in, one per line', () => {
  assert.equal(
    format("select a, b, count(*) as n from users u left join orders o on o.user_id = u.id where u.active = 1 and u.vip or u.staff group by a, b having count(*) > 2 order by n desc limit 10;"),
    lines(
      'select',
      '  a,',
      '  b,',
      '  count(*) as n',
      'from',
      '  users u',
      '  left join orders o on o.user_id = u.id',
      'where',
      '  u.active = 1',
      '  and u.vip',
      '  or u.staff',
      'group by',
      '  a,',
      '  b',
      'having',
      '  count(*) > 2',
      'order by',
      '  n desc',
      'limit',
      '  10;',
    ),
  );
});

test('the AND of a BETWEEN stays on its line', () => {
  assert.equal(format('SELECT a FROM t WHERE d BETWEEN 1 AND 2 AND e = 3'), lines('SELECT', '  a', 'FROM', '  t', 'WHERE', '  d BETWEEN 1 AND 2', '  AND e = 3'));
});

test('a subquery goes two spaces in from the line of its parenthesis', () => {
  assert.equal(
    format('SELECT a FROM t WHERE id IN (SELECT user_id FROM orders WHERE total > 100) AND b'),
    lines('SELECT', '  a', 'FROM', '  t', 'WHERE', '  id IN (', '    SELECT', '      user_id', '    FROM', '      orders', '    WHERE', '      total > 100', '  )', '  AND b'),
  );
  assert.equal(
    format('WITH recent AS (SELECT * FROM orders) SELECT count(*) FROM recent'),
    lines('WITH', '  recent AS (', '    SELECT', '      *', '    FROM', '      orders', '  )', 'SELECT', '  count(*)', 'FROM', '  recent'),
  );
});

test('inside the parentheses of a function, a list or a window, nothing breaks', () => {
  assert.equal(
    format('select row_number() over (partition by a order by b) as rn, extract(year from d) from t where c in (1, 2, 3)'),
    lines('select', '  row_number() over (partition by a order by b) as rn,', '  extract(year from d)', 'from', '  t', 'where', '  c in (1, 2, 3)'),
  );
});

test('CASE puts each WHEN and its ELSE on a line, its END back on its margin', () => {
  assert.equal(
    format("select case when a > 1 then 'big' else 'small' end as size from t"),
    lines('select', '  case', "    when a > 1 then 'big'", "    else 'small'", '  end as size', 'from', '  t'),
  );
});

test('the columns of a CREATE TABLE take a line each', () => {
  assert.equal(
    format('create table users (id serial primary key, price numeric(10, 2), primary key (id, price));'),
    lines('create table users (', '  id serial primary key,', '  price numeric(10, 2),', '  primary key (id, price)', ');'),
  );
});

test('INSERT, UPDATE and DELETE', () => {
  assert.equal(format("insert into t (a, b) values (1, 'x'), (2, 'y');"), lines('insert into', '  t (a, b)', 'values', "  (1, 'x'),", "  (2, 'y');"));
  assert.equal(format('UPDATE users SET name = 1, b = 2 WHERE id = 3'), lines('UPDATE', '  users', 'SET', '  name = 1,', '  b = 2', 'WHERE', '  id = 3'));
  assert.equal(format('delete from t where a = 1'), lines('delete from', '  t', 'where', '  a = 1'));
});

test('two statements are a blank line apart', () => {
  assert.equal(format('SELECT 1; SELECT 2;'), lines('SELECT', '  1;', '', 'SELECT', '  2;'));
});

test('a statement whose words are not clauses stays on its line', () => {
  assert.equal(format('GRANT SELECT, INSERT ON t TO bob'), 'GRANT SELECT, INSERT ON t TO bob');
  assert.equal(format('alter table t  add column x int,\n drop column y'), 'alter table t add column x int, drop column y');
});

test('the words keep their case, the strings, the names and the comments stay as written', () => {
  assert.equal(
    format("SeLeCt 'a  b', \"Col  One\", [order  id] /* two  spaces */ FROM t"),
    lines('SeLeCt', "  'a  b',", '  "Col  One",', '  [order  id] /* two  spaces */', 'FROM', '  t'),
  );
});

test('a comment keeps its line, and a comment of a line never takes what follows it', () => {
  assert.equal(format('select a, -- first\n  -- own line\n  b from t'), lines('select', '  a, -- first', '  -- own line', '  b', 'from', '  t'));
  assert.equal(format('select a -- the a\n, b from t'), lines('select', '  a -- the a', '  ,', '  b', 'from', '  t'));
  assert.equal(format('-- header\n/* block */\nselect a from t'), lines('-- header', '/* block */', 'select', '  a', 'from', '  t'));
});

test('where two tokens touched, a line break may part them, never a space', () => {
  assert.equal(format('select a/*x*/from t'), lines('select', '  a/*x*/', 'from', '  t'));
  assert.equal(format("select E'it\\'s', $1::int, t.from from t"), lines('select', "  E'it\\'s',", '  $1::int,', '  t.from', 'from', '  t'));
});

test('only the spaces and the line breaks change, and a text formatted stays as it is', () => {
  const texts = [
    "select a, b, count(*) from users u left join orders o on o.user_id = u.id and o.status = 'paid' where u.active = 1 group by a, b",
    'SELECT DISTINCT name FROM t WHERE id IN (SELECT user_id FROM orders) AND x IS DISTINCT FROM y',
    'WITH a AS (SELECT 1), b AS (SELECT 2) SELECT * FROM a, b',
    "select case when a then case when b then 1 else 2 end else 3 end from t",
    'select a -- the a\n, b /* the b */ from t -- end',
    'MERGE INTO t USING s ON t.id = s.id WHEN MATCHED THEN UPDATE SET a = s.a WHEN NOT MATCHED THEN INSERT (a) VALUES (s.a)',
    'insert into t (a) values (1) on conflict (a) do update set a = excluded.a where t.b = 1',
    '(select a from t) union all (select b from u) order by 1',
    'select coalesce((select max(a) from t), 0), sum(case when b then 1 else 0 end) from t',
    'CREATE OR REPLACE FUNCTION f(x int) RETURNS int AS $$ SELECT x + 1; $$ LANGUAGE sql;',
    'SELECT TOP 10 [order id] FROM dbo.[orders] WHERE x = @p',
    'create view v as select a from t; drop table t;',
  ];
  for (const text of texts) {
    const once = format(text);
    assert.deepEqual(shape(once), shape(text), text);
    assert.equal(format(once), once, text);
  }
});

test('a text that ended with a line break keeps one', () => {
  assert.equal(format('select a from t\n'), lines('select', '  a', 'from', '  t', ''));
});

test('a text that cannot be read is said where, and left as it is', () => {
  assert.deepEqual(formatSql("select 'abc from t"), { ok: false, message: 'unclosed string at line 1, column 8', offset: 7 });
  assert.deepEqual(formatSql('select "abc from t'), { ok: false, message: 'unclosed quoted name at line 1, column 8', offset: 7 });
  assert.deepEqual(formatSql('select a /* from t'), { ok: false, message: 'unclosed comment at line 1, column 10', offset: 9 });
  assert.deepEqual(formatSql('select a\nfrom (select b'), { ok: false, message: 'unclosed “(” at line 2, column 6', offset: 14 });
  assert.deepEqual(formatSql('select a) from t'), { ok: false, message: 'unexpected “)” at line 1, column 9', offset: 8 });
});

test('a quote escaped by a backslash, as MySQL writes it, is read when nothing else can be', () => {
  assert.equal(format("select 'it\\'s' from t"), lines('select', "  'it\\'s'", 'from', '  t'));
});

test('a text reads as SQL when it starts with a statement, comments left out', () => {
  for (const text of [
    'select 1',
    '  SELECT a FROM t',
    '-- the users\n/* all of them */\nselect * from users',
    '(select a from t) union (select b from u)',
    'WITH recent AS (select 1) select * from recent',
    'with recursive t(n) as (select 1) select n from t',
    'INSERT INTO t VALUES (1)',
    'update t set a = 1',
    'DELETE FROM t',
    'MERGE INTO t USING s ON 1 = 1',
    'create table t (a int)',
    'CREATE OR REPLACE VIEW v AS SELECT 1',
    'create unique index i on t (a)',
    'DROP TABLE t',
    'truncate table t',
    'EXPLAIN ANALYZE SELECT 1',
    'grant select on t to bob',
  ]) {
    assert.ok(looksLikeSql(text), text);
  }
  for (const text of [
    '',
    '{"a": 1}',
    'host = localhost',
    'With this setting, the server starts.',
    'Update the packages, then restart.',
    'Delete the old logs.',
    'Create a user for the service.',
    'drop the table',
    '-- a comment alone',
    '2026-12-04T10:05:40 GET /api/users 200',
  ]) {
    assert.ok(!looksLikeSql(text), text);
  }
});
