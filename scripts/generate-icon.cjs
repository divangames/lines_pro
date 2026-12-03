// Deterministic brand artwork; no external image libraries.
const fs = require('node:fs'), path = require('node:path'), zlib = require('node:zlib');
const root = path.join(__dirname, '..', 'assets');
function crc(b) { let c=0xffffffff; for(const v of b){c^=v;for(let i=0;i<8;i++)c=(c>>>1)^((c&1)?0xedb88320:0);}return (c^0xffffffff)>>>0; }
function chunk(type,b){const t=Buffer.from(type), n=Buffer.alloc(4), c=Buffer.alloc(4);n.writeUInt32BE(b.length);c.writeUInt32BE(crc(Buffer.concat([t,b])));return Buffer.concat([n,t,b,c]);}
function pixels(size){const b=Buffer.alloc(size*size*4);for(let y=0;y<size;y++)for(let x=0;x<size;x++){let r=0,g=0,bl=0,a=0;for(let sy=0;sy<4;sy++)for(let sx=0;sx<4;sx++){const px=(x+(sx+.5)/4)*32/size,py=(y+(sy+.5)/4)*32/size;const qx=Math.max(Math.abs(px-16)-8,0),qy=Math.max(Math.abs(py-16)-8,0);if(qx*qx+qy*qy>49)continue;let white=false;for(const ax of [8,16]){const t=Math.max(0,Math.min(1,((px-ax)*8+(py-23)*-14)/260));if((px-ax-t*8)**2+(py-23+t*14)**2<=1.85**2)white=true;}a++;r+=white?255:23;g+=white?255:89;bl+=white?255:232;}const i=(y*size+x)*4;if(a){b[i]=Math.round(r/a);b[i+1]=Math.round(g/a);b[i+2]=Math.round(bl/a);b[i+3]=Math.round(a*255/16);}}return b;}
function png(size,rgba){const h=Buffer.alloc(13);h.writeUInt32BE(size,0);h.writeUInt32BE(size,4);h[8]=8;h[9]=6;const rows=[];for(let y=0;y<size;y++)rows.push(Buffer.from([0]),rgba.subarray(y*size*4,(y+1)*size*4));return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',h),chunk('IDAT',zlib.deflateSync(Buffer.concat(rows))),chunk('IEND',Buffer.alloc(0))]);}
const sizes=[16,20,24,32,40,48,64,128,256], images=sizes.map(s=>png(s,pixels(s)));
const header=Buffer.alloc(6+16*sizes.length);header.writeUInt16LE(1,2);header.writeUInt16LE(sizes.length,4);let offset=header.length;
sizes.forEach((s,i)=>{const p=6+i*16;header[p]=header[p+1]=s===256?0:s;header.writeUInt16LE(1,p+4);header.writeUInt16LE(32,p+6);header.writeUInt32LE(images[i].length,p+8);header.writeUInt32LE(offset,p+12);offset+=images[i].length;});
fs.writeFileSync(path.join(root,'linea.ico'),Buffer.concat([header,...images]));
fs.writeFileSync(path.join(root,'linea-icon.png'),images.at(-1));
for(const size of [32,64])fs.writeFileSync(path.join(root,`linea-icon-${size}.rgba`),pixels(size));
