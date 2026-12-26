"""How quick Booki is to the eye, from the films of the measure "pace": after a
button is let go, when something is first seen, when most of it is there, when
all of it rests, and in how many pictures.   python3 scripts/pace.py FOLDER…"""
import re,subprocess,sys,numpy as np
from collections import defaultdict
from pathlib import Path
W,H=600,330
def film(path):
    ask=['ffprobe','-v','error','-select_streams','v','-show_entries','frame=pts_time','-of','csv=p=0',path]
    times=[float(one.strip(', ')) for one in subprocess.run(ask,capture_output=True,text=True).stdout.split() if one.strip(', ')]
    raw=subprocess.run(['ffmpeg','-v','error','-i',path,'-fps_mode','passthrough','-vf',f'scale={W}:{H}:flags=area','-f','rawvideo','-pix_fmt','gray','-'],capture_output=True).stdout
    a=np.frombuffer(raw,np.uint8).reshape(-1,H,W).astype(np.int16); n=min(len(a),len(times))
    return np.array(times[:n])*1000,a[:n]
def look(t,a,since,until):
    at=np.arange(since-1,until)
    first,last=a[at[0]].copy(),a[at[-1]]
    where=np.abs(last-first)>10; where[:22,:22]=False      # the lamp
    if where.sum()<80: return None
    away=np.array([np.abs(a[i]-last)[where].mean() for i in at]); away/=max(away[0],1)
    ms=t[at]-t[since]
    begins=next(k for k in range(len(at)) if away[k]<.97)
    most=next(k for k in range(len(at)) if away[k]<.15)
    rests=next(k for k in range(len(at)) if (away[k:]<.03).all())
    seen=len({round(x,2) for x in away[max(begins-1,0):rests+1]})
    return ms[begins],ms[most],ms[rests],seen
for folder in sys.argv[1:]:
    for line in open(Path(folder)/'did.txt',encoding='utf-8',errors='replace'):
        found=re.match(r'(pace-[\w-]+): (.*, end)$',line.strip())
        if not found: continue
        t,a=film(str(Path(folder)/f'{found[1]}.mp4')); names=found[2].split(', ')
        lamp=a[:,4:14,4:14].mean((1,2))>128; turns=[i for i in range(1,len(lamp)) if lamp[i]!=lamp[i-1]]
        print(f'{found[1]}: {len(a)/(t[-1]-t[0])*1000:.0f} pictures a second, {len(turns)} turns for {len(names)} names')
        if len(turns)!=len(names): continue
        all_=defaultdict(list)
        for name,since,until in zip(names,turns,turns[1:]):
            seen=look(t,a,since,until)
            if seen: all_[name].append(seen)
        for name,seen in all_.items():
            begins,most,rests,n=np.median(np.array(seen),0)
            print(f'   {name:13} seen {begins:4.0f}   most {most:4.0f}   rests {rests:4.0f} ms   in {n:2.0f} pictures   ({len(seen)} times)')
