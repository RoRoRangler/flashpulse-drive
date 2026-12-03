#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { parseEnv } from 'node:util';
import { sign } from 'node:crypto';
import { spawnSync } from 'node:child_process';

const bundle = 'app.flashpulse.drive';
const version = '2026.12.0';
const trust = 'https://rororangler.github.io/flashpulse-drive/trust/';
const origin = 'https://api.appstoreconnect.apple.com';
class ReleaseError extends Error {}
function requireValue(value, message) {
  if (!value) throw new ReleaseError(message);
  return value;
}
async function main() {
  const [mode, file, ...extra] = process.argv.slice(2);
  const upload = ['--upload-mac', '--upload-ios'].includes(mode);
  requireValue(!extra.length && (upload ? file && fs.statSync(file).isFile() :
    !file && ['--check','--sync-metadata'].includes(mode)),
    'Usage: --check | --sync-metadata | --upload-mac <pkg> | --upload-ios <ipa>');
  const home = os.homedir();
  const fallback = path.join(home, '.claude', '.env');
  const env = {...(fs.existsSync(fallback) ? parseEnv(fs.readFileSync(fallback, 'utf8')) : {}), ...process.env};
  const kid = requireValue(env.ASC_KEY_ID, 'Missing ASC_KEY_ID');
  requireValue(/^[a-z0-9]+$/i.test(kid), 'Invalid ASC_KEY_ID format');
  const iss = requireValue(env.ASC_ISSUER_ID, 'Missing ASC_ISSUER_ID');
  const filename = 'AuthKey_' + kid + '.p8';
  const keyPath = env.ASC_KEY_PATH || path.join(home, '.appstoreconnect', 'private_keys', filename);
  const key = fs.readFileSync(keyPath);
  async function request(endpoint, method='GET', body) {
    const url = new URL(endpoint, origin);
    requireValue(url.origin === origin, 'Unexpected pagination host');
    const encode = obj => Buffer.from(JSON.stringify(obj)).toString('base64url');
    const iat = Math.floor(Date.now()/1000);
    const payload = encode({alg:'ES256', kid, typ:'JWT'}) + '.' + encode({iss, iat, exp:iat+600, aud:'appstoreconnect-v1'});
    const signature = sign('sha256', Buffer.from(payload), {key, dsaEncoding:'ieee-p1363'}).toString('base64url');
    const res = await fetch(url, {method, redirect:'error', headers:{Authorization:'Bearer '+payload+'.'+signature,
      'Content-Type':'application/json'}, body:body && JSON.stringify(body)});
    requireValue(res.ok, method+' '+url.pathname.split('/')[2]+' failed (HTTP '+res.status+')');
    if (res.status !== 204) return res.json();
  }
  async function list(endpoint) {
    const rows = [];
    while (endpoint) {
      const page = await request(endpoint);
      rows.push(...page.data);
      endpoint = page.links?.next;
    }
    return rows;
  }
  const [app] = await list('/v1/apps?filter[bundleId]='+bundle);
  if (mode === '--check') {
    const ids = await list('/v1/bundleIds?filter[identifier]='+bundle);
    console.log('Bundle ID', bundle, ids.length ? '(registered)' : '(absent)', 'App ID', app?.id ?? '(absent)');
    for (const [endpoint,fields] of [
      ['/v1/certificates',['certificateType','expirationDate']],
      ['/v1/profiles',['profileType','profileState','expirationDate']],
      ...(app ? [['/v1/builds?filter[app]='+app.id,['version','processingState']]] : [])
    ]) {
      console.log(endpoint.split('?')[0]);
      console.table((await list(endpoint)).map(({attributes}) => Object.fromEntries(fields.map(f=>[f,attributes[f]]))));
    }
    return;
  }
  requireValue(app, 'Create the app record in App Store Connect first.');
  if (upload) {
    const mac = mode === '--upload-mac';
    requireValue(path.extname(file) === (mac ? '.pkg' : '.ipa'), 'Unexpected package extension');
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(),'asc-upload-'));
    try {
      fs.symlinkSync(path.resolve(keyPath), path.join(tmp,filename));
      const result = spawnSync('xcrun',['altool','--upload-package',file,'--platform',mac?'macos':'ios',
        '--apple-id',app.id,'--bundle-id',bundle,'--bundle-short-version-string',version,
        '--bundle-version',(mac?env.MAS_BUILD_NUMBER:env.IOS_BUILD_NUMBER)||'1',
        '--apiKey',kid,'--apiIssuer',iss],{stdio:'ignore',env:{...process.env,API_PRIVATE_KEYS_DIR:tmp}});
      requireValue(result.status === 0,'altool upload failed. Check package, build number and API access.');
      console.log('Package uploaded.');
    } finally { fs.rmSync(tmp,{recursive:true,force:true}); }
    return;
  }
  const worksheet = fs.readFileSync(new URL('../docs/APP_STORE_SUBMISSION.md',import.meta.url),'utf8');
  function section(title) {
    return requireValue(worksheet.split('## '+title+'\n')[1]?.split('\n## ')[0].trim(),'Missing worksheet section '+title);
  }
  async function patch(row, attributes) {
    if (Object.entries(attributes).every(([k,v])=>row.attributes[k]===v)) return;
    await request('/v1/'+row.type+'/'+row.id,'PATCH',{data:{type:row.type,id:row.id,attributes}});
  }
  const infos = await list('/v1/apps/'+app.id+'/appInfos');
  const info = infos.find(i=>i.attributes.appStoreState==='PREPARE_FOR_SUBMISSION') ?? infos[0];
  requireValue(info,'No app information record');
  const locale = rows => requireValue(rows.find(r=>r.attributes.locale==='en-US'),'Missing en-US localization');
  await patch(locale(await list('/v1/appInfos/'+info.id+'/appInfoLocalizations')),{
    privacyPolicyUrl:trust+'#privacy',subtitle:'SSD & SD Card Speed Test'});
  for (const platform of ['MAC_OS','IOS']) {
    const endpoint = '/v1/apps/'+app.id+'/appStoreVersions';
    let [row] = await list(endpoint+'?filter[platform]='+platform+'&filter[versionString]='+version);
    if (!row) row = (await request('/v1/appStoreVersions','POST',{data:{type:'appStoreVersions',
      attributes:{platform,versionString:version},relationships:{app:{data:{type:'apps',id:app.id}}}}})).data;
    await patch(locale(await list('/v1/appStoreVersions/'+row.id+'/appStoreVersionLocalizations')),{
      supportUrl:trust+'#support',description:section(platform==='IOS'?'iOS and iPadOS description':'macOS description'),
      promotionalText:section('Promotional text'),keywords:'storage,benchmark,flash,memory,read,write,speed,disk,folder,space,utilities'});
    console.log(platform,version,'metadata synchronized');
  }
  const pricePoints = await list('/v1/apps/'+app.id+'/appPricePoints?filter[territory]=USA&limit=200');
  const free = requireValue(pricePoints.find(point => /^0(?:\.0+)?$/.test(point.attributes.customerPrice)),
    'Free price point unavailable in the US base territory.');
  const price = {type:'appPrices',id:'${free-price}'};
  await request('/v1/appPriceSchedules','POST',{
    data:{type:'appPriceSchedules',relationships:{
      app:{data:{type:'apps',id:app.id}},baseTerritory:{data:{type:'territories',id:'USA'}},
      manualPrices:{data:[price]}
    }},
    included:[{...price,attributes:{startDate:null},relationships:{
      appPricePoint:{data:{type:'appPricePoints',id:free.id}}
    }}]
  });
  console.log('Free price schedule synchronized using the US base territory.');
  console.log('App Privacy: review the collection practices and publish Data Not Collected.');
  requireValue(info.attributes.appStoreAgeRating === 'FOUR_PLUS',
    'Review the age-rating questionnaire in App Store Connect. The 4+ rating is unconfirmed.');
  console.log('Age rating confirmed: 4+.');
}
main().catch(error=>{
  console.error(error instanceof ReleaseError ? error.message : 'Release operation failed. Check credentials, files and connectivity.');
  process.exitCode=1;
});
