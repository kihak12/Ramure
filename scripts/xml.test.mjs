// Tests of the XML formatter of the text comparator (src/domain/compare/model/xml.ts, guidelines
// 9.29). Run by `npm test`: Node reads the TypeScript file as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { formatXml, looksLikeXml } from '../src/domain/compare/model/xml.ts';

/** The text formatted; the test fails when it cannot be. */
const format = (text) => {
  const done = formatXml(text);
  assert.ok(done.ok, done.ok ? '' : done.message);
  return done.text;
};
const lines = (...rows) => rows.join('\n');
/** The text without the spaces and the line breaks XML lets change: between two tags, and
 *  inside a tag outside its values. */
const bare = (text) =>
  text
    .replace(/>[ \t\n\r]+</g, '><')
    .replace(/<[^!?>][^>]*>/g, (tag) => tag.replace(/("[^"]*"|'[^']*')|[ \t\n\r]+/g, (m, value) => value ?? ' ').replace(/ ?= ?/g, '=').replace(/ (\/?>)$/, '$1'))
    .trim();

test('each element starts its line, its children two spaces in, its end tag on its margin', () => {
  assert.equal(
    format('<config><server host="a" port="80"/><users><user id="1"><name>Alice</name></user></users></config>'),
    lines('<config>', '  <server host="a" port="80"/>', '  <users>', '    <user id="1">', '      <name>Alice</name>', '    </user>', '  </users>', '</config>'),
  );
});

test('the declaration, the DOCTYPE, the comments and the instructions take a line of their own', () => {
  assert.equal(
    format('<?xml version="1.0"?><!DOCTYPE note [<!ELEMENT note (to)> <!ATTLIST note id CDATA "a>b">]><!-- top --><note><!-- inside --><?pi x?><to>a</to></note>'),
    lines('<?xml version="1.0"?>', '<!DOCTYPE note [<!ELEMENT note (to)> <!ATTLIST note id CDATA "a>b">]>', '<!-- top -->', '<note>', '  <!-- inside -->', '  <?pi x?>', '  <to>a</to>', '</note>'),
  );
});

test('an element that holds text keeps all it holds as written, between its tags', () => {
  assert.equal(format('<a><b>  two  spaces </b></a>'), lines('<a>', '  <b>  two  spaces </b>', '</a>'));
  assert.equal(format('<a><p>Hello <b  >you</b>!\n  Bye</p></a>'), lines('<a>', '  <p>Hello <b  >you</b>!\n  Bye</p>', '</a>'));
  assert.equal(format('<a><c><![CDATA[x < y]]></c></a>'), lines('<a>', '  <c><![CDATA[x < y]]></c>', '</a>'));
  assert.equal(format('<a><b>&amp;</b></a>'), lines('<a>', '  <b>&amp;</b>', '</a>'));
});

test('xml:space="preserve" keeps all the element holds, its children included', () => {
  assert.equal(format('<a><pre xml:space="preserve">\n  <b> x </b>\n</pre><c><d/></c></a>'), lines('<a>', '  <pre xml:space="preserve">\n  <b> x </b>\n</pre>', '  <c>', '    <d/>', '  </c>', '</a>'));
  assert.equal(format('<a xml:space="preserve"><b xml:space="default">\n<c/></b></a>'), '<a xml:space="preserve"><b xml:space="default">\n<c/></b></a>');
});

test('an element with nothing in it closes on its line', () => {
  assert.equal(format('<a><b></b><c>  \n </c><d/><e /></a>'), lines('<a>', '  <b></b>', '  <c></c>', '  <d/>', '  <e/>', '</a>'));
});

test('inside a tag, the attributes are one space apart, their values as written', () => {
  assert.equal(format('<a\n  x = "1"\n  y=\'two  words\'   z="a\nb"\n/>'), '<a x="1" y=\'two  words\' z="a\nb"/>');
  assert.equal(format('<a  b="1" ></a  >'), '<a b="1"></a>');
});

test('several elements side by side are laid out one after the other', () => {
  assert.equal(format('<a>1</a> <b><c/></b>\n\n<!-- end -->'), lines('<a>1</a>', '<b>', '  <c/>', '</b>', '<!-- end -->'));
});

test('only the spaces and the line breaks change, and a text formatted stays as it is', () => {
  const texts = [
    '<?xml version="1.0" encoding="UTF-8"?>\n<project xmlns="http://maven.apache.org/POM/4.0.0">\n    <modelVersion>4.0.0</modelVersion>\n    <dependencies>\n        <dependency>\n            <groupId>junit</groupId>\n            <scope>test</scope>\n        </dependency>\n    </dependencies>\n</project>',
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><g fill="none"><path d="M1 1 L 15 15"/><circle cx="8" cy="8" r="3"/></g></svg>',
    '<root><item a="1">x</item><item a="2"><![CDATA[<raw>]]></item><!-- c --><mixed>t<i>u</i>v</mixed></root>',
    '<soap:Envelope xmlns:soap="urn:x"><soap:Body><m:Get xmlns:m="urn:m"><m:Id>7</m:Id></m:Get></soap:Body></soap:Envelope>',
    '<a>\n  <b>\n    <c>deep</c>\n  </b>\n</a>\n',
  ];
  for (const text of texts) {
    const once = format(text);
    assert.equal(bare(once), bare(text), text);
    assert.equal(format(once), once, text);
  }
});

test('a text that ended with a line break keeps one', () => {
  assert.equal(format('<a><b/></a>\n'), lines('<a>', '  <b/>', '</a>', ''));
});

test('a text that cannot be read is said where, and left as it is', () => {
  const error = (text) => {
    const done = formatXml(text);
    assert.ok(!done.ok, text);
    return { message: done.message, offset: done.offset };
  };
  assert.deepEqual(error('<list>\n  <item>a\n</list>'), { message: '“</list>” does not close “<item>” at line 3, column 1', offset: 17 });
  assert.deepEqual(error('<a>\n  <b>'), { message: '“<b>” never closed at line 2, column 3', offset: 6 });
  assert.deepEqual(error('<a/></a>'), { message: 'unexpected “</a>” at line 1, column 5', offset: 4 });
  assert.deepEqual(error('<a x="1></a>'), { message: 'unclosed attribute value at line 1, column 6', offset: 5 });
  assert.deepEqual(error('<a><b'), { message: 'unclosed tag at line 1, column 4', offset: 3 });
  assert.deepEqual(error('<a><!-- x </a>'), { message: 'unclosed comment at line 1, column 4', offset: 3 });
  assert.deepEqual(error('<a><![CDATA[x</a>'), { message: 'unclosed CDATA section at line 1, column 4', offset: 3 });
  assert.deepEqual(error('<!DOCTYPE a [<!ENTITY x "y">'), { message: 'unclosed DOCTYPE at line 1, column 1', offset: 0 });
  assert.deepEqual(error('<a>1 < 2</a>'), { message: 'unexpected “<” at line 1, column 6', offset: 5 });
  assert.deepEqual(error('<a/>\nloose text'), { message: 'text outside an element at line 2, column 1', offset: 5 });
  assert.deepEqual(error('<a></a b>'), { message: 'unexpected “b” at line 1, column 8', offset: 7 });
});

test('a text reads as XML when it starts with a declaration, a DOCTYPE or an element', () => {
  for (const text of [
    '<a/>',
    '  <?xml version="1.0"?><a/>',
    '<?xml-stylesheet href="s.xsl"?>',
    '<!-- the config -->\n<config>',
    '<!DOCTYPE note SYSTEM "note.dtd">',
    '<svg xmlns="http://www.w3.org/2000/svg">',
    '<soap:Envelope>',
    '﻿<root>',
    '<html xmlns="http://www.w3.org/1999/xhtml"><body/></html>',
  ]) {
    assert.ok(looksLikeXml(text), text);
  }
  for (const text of [
    '',
    '{"a": 1}',
    'select * from t',
    '<!DOCTYPE html>\n<html>',
    '<!doctype html><p>',
    '<html><body><br></body></html>',
    '<HTML lang="en">',
    '<https://example.com>',
    '<someone@example.com>',
    '<134>Dec  8 10:05:40 host sshd[42]: Accepted',
    'a < b',
    '<?php echo 1; ?>',
    '<!-- a comment alone -->',
    '< a>',
  ]) {
    assert.ok(!looksLikeXml(text), text);
  }
});
