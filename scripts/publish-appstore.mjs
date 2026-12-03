#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { parseEnv } from 'node:util';
import { createHash, sign } from 'node:crypto';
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
    mode === '--upload-screenshots' ? !!file : !file && ['--check','--doctor','--sync-metadata'].includes(mode)),
    'Usage: --doctor | --upload-screenshots <dir> | --check | --sync-metadata | --upload-mac <pkg> | --upload-ios <ipa>');
  const home = os.homedir();
  const fallback = path.join(home, '.claude', '.env');
  const env = {...(fs.existsSync(fallback) ? parseEnv(fs.readFileSync(fallback, 'utf8')) : {}), ...process.env};
  const doctor = mode === '--doctor';
  const screenshots = mode === '--upload-screenshots';
  function report(ok, label) {
    console.log(ok ? 'PASS' : 'MISSING', label);
    if (!ok) process.exitCode = 1;
  }
  const groups = [];
  if (doctor || screenshots) {
    const root = file || env.ASC_SCREENSHOTS_DIR || 'screenshots';
    for (const [folder, platform, display] of [
      ['macos','MAC_OS','APP_DESKTOP'], ['iphone','IOS','APP_IPHONE_67'],
      ['ipad','IOS','APP_IPAD_PRO_3GEN_129']
    ]) {
      const dir = path.join(root, folder);
      const files = fs.existsSync(dir) && fs.statSync(dir).isDirectory()
        ? fs.readdirSync(dir, {withFileTypes:true}).filter(entry => entry.isFile() && /\.png$/i.test(entry.name))
          .map(entry => entry.name).sort() : [];
      groups.push({dir, files, platform, display});
      if (doctor) report(files.length > 0 && files.length <= 10, dir + ' (1–10 PNGs)');
    }
    if (doctor) report(fs.existsSync(new URL('../docs/APP_STORE_SUBMISSION.md',import.meta.url)), 'Submission worksheet');
  }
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
  if (doctor) {
    const [id] = await list('/v1/bundleIds?filter[identifier]='+bundle);
    report(id, 'Registered bundle '+bundle);
    report(app, 'App Store Connect app record');
    const certs = await list('/v1/certificates');
    const profiles = id ? await list('/v1/bundleIds/'+id.id+'/profiles') : [];
    for (const [type, legacyCert] of [['MAC_APP_STORE','MAC_APP_DISTRIBUTION'],['IOS_APP_STORE','IOS_DISTRIBUTION']]) {
      const active = profiles.filter(({attributes:a}) => a.profileType === type &&
        a.profileState === 'ACTIVE' && Date.parse(a.expirationDate) > Date.now());
      report(active.length, type+' active profile for bundle');
      const eligible = certs.filter(({attributes:a}) => [legacyCert,'DISTRIBUTION'].includes(a.certificateType) &&
        Date.parse(a.expirationDate) > Date.now());
      let paired = false;
      for (const profile of active) {
        const linked = await list('/v1/profiles/'+profile.id+'/certificates');
        if (linked.some(cert => eligible.some(row => row.id === cert.id))) paired = true;
      }
      report(paired, type+' distribution certificate linked to active profile');
    }
    if (!app) return;
  }
  if (doctor || screenshots) {
    requireValue(app, 'Create the app record for '+bundle+' in App Store Connect, then retry.');
    const jobs = [];
    for (const {dir, files, platform, display} of groups) {
      const [row] = await list('/v1/apps/'+app.id+'/appStoreVersions?filter[platform]='+platform+'&filter[versionString]='+version);
      const locales = row ? await list('/v1/appStoreVersions/'+row.id+'/appStoreVersionLocalizations') : [];
      const locale = locales.find(item => item.attributes.locale === 'en-US');
      if (doctor) {
        report(locale?.attributes.description && locale.attributes.supportUrl && locale.attributes.keywords,
          platform+' '+version+' en-US metadata ('+(row?.attributes.appStoreState || 'missing version')+')');
        continue;
      }
      requireValue(locale, 'Create '+platform+' '+version+' and its en-US localization first.');
      requireValue(files.length && files.length <= 10, 'Provide 1–10 PNG files in '+dir);
      for (const name of files) {
        const bytes = fs.readFileSync(path.join(dir,name));
        requireValue(bytes.length >= 24 && bytes.subarray(0,8).toString('hex') === '89504e470d0a1a0a', 'Invalid PNG: '+name);
        jobs.push({locale, display, name, bytes});
      }
    }
    function relationship(type,id) { return {data:{type,id}}; }
    for (const {locale,display,name,bytes} of jobs) {
      const sets = await list('/v1/appStoreVersionLocalizations/'+locale.id+'/appScreenshotSets');
      let set = sets.find(item => item.attributes.screenshotDisplayType === display);
      if (!set) set = (await request('/v1/appScreenshotSets','POST',{data:{type:'appScreenshotSets',
        attributes:{screenshotDisplayType:display},relationships:{appStoreVersionLocalization:relationship(locale.type,locale.id)}}})).data;
      const checksum = createHash('md5').update(bytes).digest('hex');
      const existing = (await list('/v1/appScreenshotSets/'+set.id+'/appScreenshots')).find(item => item.attributes.fileName === name);
      if (existing) {
        requireValue(existing.attributes.sourceFileChecksum === checksum && existing.attributes.assetDeliveryState?.state === 'COMPLETE',
          'Inspect existing screenshot in App Store Connect before retrying: '+name);
        continue;
      }
      const asset = (await request('/v1/appScreenshots','POST',{data:{type:'appScreenshots',
        attributes:{fileName:name,fileSize:bytes.length},relationships:{appScreenshotSet:relationship(set.type,set.id)}}})).data;
      let offset = 0;
      for (const part of asset.attributes.uploadOperations.sort((a,b)=>a.offset-b.offset)) {
        requireValue(part.offset === offset && Number.isSafeInteger(part.length) && part.length > 0 &&
          offset+part.length <= bytes.length && new URL(part.url).protocol === 'https:', 'Invalid screenshot upload operation');
        const response = await fetch(part.url,{method:part.method,redirect:'error',
          headers:Object.fromEntries(part.requestHeaders.map(h=>[h.name,h.value])),body:bytes.subarray(offset,offset+part.length)});
        requireValue(response.ok,'Part upload failed for '+name);
        offset += part.length;
      }
      requireValue(offset === bytes.length,'Incomplete upload for '+name);
      const endpoint = '/v1/appScreenshots/'+asset.id;
      let result = (await request(endpoint,'PATCH',{data:{type:asset.type,id:asset.id,attributes:{uploaded:true,sourceFileChecksum:checksum}}})).data;
      for (let attempt=0; attempt<30 && ['AWAITING_UPLOAD','UPLOAD_COMPLETE'].includes(result.attributes.assetDeliveryState?.state); attempt++) {
        await new Promise(resolve=>setTimeout(resolve,2000));
        result = (await request(endpoint)).data;
      }
      requireValue(result.attributes.assetDeliveryState?.state === 'COMPLETE' && result.attributes.sourceFileChecksum === checksum,
        'Check screenshot processing in App Store Connect: '+name);
      console.log(display,name,'verified');
    }
    return;
  }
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
