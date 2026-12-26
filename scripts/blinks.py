"""What blinks in a film of the screen: something that is seen, goes and comes back
(or the other way) within nine pictures.   python3 scripts/blinks.py FILM.mp4…"""
import subprocess,sys,numpy as np
from concurrent.futures import ThreadPoolExecutor
W,H=480,270
def look(f):
    raw=subprocess.run(['ffmpeg','-v','error','-i',f,'-vf',f'scale={W}:{H}:flags=area','-f','rawvideo','-pix_fmt','rgb24','-'],capture_output=True).stdout
    a=np.frombuffer(raw,np.uint8).reshape(-1,H,W,3).astype(np.int16); n=len(a); found=[]; i=14
    while i<n-1:
        d=np.abs(a[i]-a[i-1]).max(2)>26
        if d.sum()>500:
            for j in range(i+1,min(i+9,n)):
                # of what changed, how much is again as it was
                back=(np.abs(a[j]-a[i-1]).max(2)<12)&d
                stays=(np.abs(a[j-1]-a[i-1]).max(2)>26)&d
                if back.sum()>.6*d.sum() and stays.sum()>.3*d.sum():
                    ys,xs=np.where(back); found.append((i,j-i,int(d.sum()),[int(xs.min()*4),int(ys.min()*4),int(xs.max()*4),int(ys.max()*4)])); i=j; break
        i+=1
    return f,n,found
with ThreadPoolExecutor(3) as p:
    for f,n,found in p.map(look,sys.argv[1:]): print('/'.join(f.split('/')[-2:]),n,len(found),found[:12])
