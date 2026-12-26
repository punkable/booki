"""How quick Booki is to the eye, from the films of the measure "moves": after
each click, when something is first seen, when most of it is there, when all of
it rests, and in how many pictures.   python3 scripts/pace.py FOLDER…"""
import re,subprocess,sys,numpy as np
from pathlib import Path
W,H=480,270
def film(path):
    times=subprocess.run(['ffprobe','-v','error','-select_streams','v','-show_entries','frame=pts_time','-of','csv=p=0',path],capture_output=True,text=True).stdout
    times=np.array([float(one.strip(', ')) for one in times.split() if one.strip(', ')])
    raw=subprocess.run(['ffmpeg','-v','error','-i',path,'-fps_mode','passthrough','-vf',f'scale={W}:{H}:flags=area','-f','rawvideo','-pix_fmt','gray','-'],capture_output=True).stdout
    a=np.frombuffer(raw,np.uint8).reshape(-1,H,W).astype(np.int16)
    n=min(len(a),len(times)); return times[:n]*1000,a[:n]
def look(t,a,click,until):
    at=np.where((t>=click-20)&(t<min(click+900,until)))[0]
    if len(at)<4: return None
    first,last=a[at[0]],a[at[-1]]
    where=np.abs(last-first)>14
    if where.sum()<60: return None
    # How much of the way from what was to what will be, picture by picture.
    way=(last-first)[where].astype(float); all_=(way*way).sum()
    part=np.array([((a[i]-first)[where]*way).sum()/all_ for i in at])
    gone=np.array([np.abs(a[i]-last)[where].mean() for i in at]); gone/=max(gone[0],1)
    ms=t[at]-click
    def when(ok): return next((ms[k] for k in range(len(ms)) if ok(k)),float('nan'))
    begins=when(lambda k:gone[k]<.97); most=when(lambda k:gone[k]<.2); rests=when(lambda k:(gone[k:]<.03).all())
    moving=(ms>=begins)&(ms<=rests); steps=np.unique(np.round(gone[moving],2)).size
    return begins,most,rests,steps
for folder in sys.argv[1:]:
    for line in open(Path(folder)/'did.txt',encoding='utf-8',errors='replace'):
        found=re.match(r'(moves-\w+): (\d+) ms, (.*)',line.strip())
        if not found: continue
        path=Path(folder)/f'{found[1]}.mp4'
        if not path.exists(): continue
        t,a=film(str(path)); marks=[(name,int(ms)) for name,ms in re.findall(r'([^,]+?) (\d+)(?:, |$)',found[3])]
        for (name,ms),(_,until) in zip(marks,marks[1:]):
            seen=look(t,a,ms,until)
            if seen: print(f'{found[1]:13} {name:20} seen {seen[0]:4.0f}  most {seen[1]:4.0f}  rests {seen[2]:4.0f} ms  in {seen[3]} pictures')
