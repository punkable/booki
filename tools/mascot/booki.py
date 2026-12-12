"""Render from repository root with blender -b -t 2 -P tools/mascot/booki.py -- 1 120."""
import bpy as b, os, sys, math
from mathutils import Vector
from math import pi, sin, cos
b.ops.wm.read_factory_settings(use_empty=True)
scene=b.context.scene
scene.render.engine='CYCLES'
scene.cycles.samples=32
scene.cycles.use_denoising=False
scene.cycles.max_bounces=3
scene.render.resolution_x=scene.render.resolution_y=320
scene.render.resolution_percentage=100
scene.render.film_transparent=True
scene.render.image_settings.color_mode='RGBA'
scene.render.fps=24

b.context.preferences.filepaths.save_version=0
scene.view_settings.view_transform='Standard'
scene.world=b.data.worlds.new('Warm studio')
scene.world.color=(.34,.32,.31)
def material(name,color):
    m=b.data.materials.new(name)
    m.diffuse_color=(*color,1)
    m.use_nodes=True
    node=m.node_tree.nodes.get('Principled BSDF')
    node.inputs['Base Color'].default_value=(*color,1)
    node.inputs['Roughness'].default_value=.68
    node.inputs['Specular IOR Level'].default_value=.22
    node.inputs['Sheen Weight'].default_value=.07
    return m
tan=material('Booki honey',(.69,.355,.142))
brown=material('Cinnamon',(.41,.203,.093))
ink=material('Ink',(.024,.019,.027))
def parent(o,p,loc,name):
    o.name=name
    o.parent=p
    o.location=loc
    return o
def joint(name,loc,p=None):
    b.ops.object.empty_add(type='PLAIN_AXES',radius=.15)
    return parent(b.context.object,p,loc,name)
def ball(name,p,loc,scale,m,squash=1):
    b.ops.mesh.primitive_uv_sphere_add(segments=48,ring_count=32)
    o=parent(b.context.object,p,loc,name)
    if squash!=1:
        for v in o.data.vertices:
            v.co=[math.copysign(abs(q)**squash,q) for q in v.co]
    o.scale=scale
    o.data.materials.append(m)
    b.ops.object.shade_smooth()
    return o
def stroke(name,p,points,r):
    c=b.data.curves.new(name,'CURVE')
    c.dimensions='3D'
    c.bevel_depth=r
    c.bevel_resolution=4
    sp=c.splines.new('BEZIER')
    sp.bezier_points.add(len(points)-1)
    for bp,pt in zip(sp.bezier_points,points):
        bp.co=pt
        bp.handle_left_type=bp.handle_right_type='AUTO'
    ob=b.data.objects.new(name,c)
    scene.collection.objects.link(ob)
    parent(ob,p,(0,0,0),name)
    c.materials.append(ink)
    for pt in [points[0],points[-1]]:ball(name+' end',p,pt,(r,r,r),ink)
root=joint('Seat',(0,0,0))
body=joint('Spine',(0,0,.46),root)
ball('Body',body,(0,.25,.59),(.84,1.06,1.03),tan,.88)
# Sections from nape to nose (depth, half-width, floor, crown).
# A continuous surface keeps the darker muzzle flush with the forehead.
head=joint('Head',(0,0,1.16),body)
sections=[
    (1.03,.04,.36,.51),(.98,.39,.04,.94),(.77,.71,-.24,1.18),
    (.31,.87,-.39,1.31),(-.24,.88,-.38,1.34),(-.71,.81,-.32,1.31),
    (-1.08,.73,-.22,1.21),(-1.33,.665,-.17,1.063),
    (-1.48,.62,-.135,.96),(-1.62,.55,-.09,.887),
    (-1.75,.37,-.015,.79),(-1.79,.19,.124,.659),(-1.8,.03,.34,.46)]
verts=[]
faces=[]
n=64
for j,(y,w,lo,hi) in enumerate(sections):
    for i in range(n):
        a=2*pi*i/n
        def rounded(v):return math.copysign(abs(v)**.84,v)
        # Curved boundary of the cinnamon patch around the nose
        dy=.18*abs(cos(a))**2 if j in (8,9) else 0
        verts.append((w*rounded(cos(a)),y+dy,(hi+lo+(hi-lo)*rounded(sin(a)))/2))
        if j:
            u=(j-1)*n+i
            v=(j-1)*n+(i+1)%n
            faces.append((u,v,v+n,u+n))
faces.extend([tuple(reversed(range(n))),tuple(range(len(verts)-n,len(verts)))])
mesh=b.data.meshes.new('Continuous profile')
mesh.from_pydata(verts,[],faces)
ob=b.data.objects.new('Head and muzzle',mesh)
scene.collection.objects.link(ob)
parent(ob,head,(0,0,0),ob.name)
for m in [tan,brown]:mesh.materials.append(m)
for poly in mesh.polygons:
    poly.use_smooth=True
    poly.material_index=int(min(poly.vertices)>=8*n)
ob.modifiers.new('Soft silhouette','SUBSURF').render_levels=2
ears=[]
for s in (-1,1):
    ear=joint('Ear',(s*.46,.41,1.10),head)
    ears.append(ear)
    ball('Ear rim',ear,(0,0,.14),(.157,.189,.24),tan,.89)
stroke('Nose',head,[(-.205,-1.724,.67),(0,-1.807,.502),(.205,-1.724,.67)],.039)
stroke('Smile',head,[(0,-1.807,.502),(0,-1.807,.32),(-.015,-1.763,.102)],.037)
# Build five interchangeable eye designs on the same head. Local X runs
# along the cheek, local Z points up and local Y points into the head.
expressions=['happy','content','excited','surprised','sad']
cream=material('Catchlight',(1,.96,.87))
rose=material('Warm cheeks',(.94,.295,.153))
eyes=[]
for name in expressions:
    pair=[]
    for s in (-1,1):
        eye=joint(name,(s*.812,-.58,.65),head)
        eye.rotation_euler.z=s*1.405
        pair.append(eye)
        if name=='happy':
            stroke(name,eye,[(-.181,.018,-.043),(0,-.008,.097),(.181,.018,-.043)],.044)
        if name=='content':
            stroke(name,eye,[(-.156,0,.016),(0,-.021,-.036),(.156,0,.016)],.038)
        if name=='excited':
            stroke(name,eye,[(-s*.137,0,.125),(s*.109,-.027,0),(-s*.137,0,-.105)],.044)
        if name in ['excited','content']:
            ball('Blush',eye,(-s*.079,-.021,-.201),(.143,.032,.067),rose)
        if name in ['surprised','sad']:
            r=.139 if name=='surprised' else .088
            ball('Eye',eye,(0,0,0),(r,.061,r*1.18),ink)
            ball('Glint',eye,(-.032,-.06,.04),(.024,.012,.024),cream)
            if name=='sad':
                stroke('Brow',eye,[(s*.14,.024,.127),(-s*.085,.006,.224)],.032)
            else:
                stroke('Brow',eye,[(-.10,.042,.235),(0,.027,.286),(.10,.042,.235)],.029)
    eyes.append(pair)
scene.frame_end=120
for f in range(1,121):
    idx=(f-1)//24
    t=((f-1)%24)/23
    k=sin(pi*t)**2
    if f%24==1:
        scene.timeline_markers.new(expressions[idx],frame=f)
        for i,pair in enumerate(eyes):
            for eye in pair:
                eye.scale=(1,)*3 if idx==i else (0,)*3
                eye.keyframe_insert('scale',frame=f)
                for fc in eye.animation_data.action.fcurves:
                    for point in fc.keyframe_points:point.interpolation='CONSTANT'
    pitch=[.11*k,-.08+.061*k,-.14+.13*k*sin(4*pi*t),-.19-.082*k,.23+.045*k][idx]
    head.rotation_euler=(pitch,.06*k,-.03+.116*k)
    head.location.z=1.16+[.065*k,0,.11*k*sin(4*pi*t),.07*k,-.06*k][idx]
    head.keyframe_insert('location',frame=f)
    head.keyframe_insert('rotation_euler',frame=f)
    for s,e in zip((-1,1),ears):
        e.rotation_euler.y=s*([.33,.53,.14,.04,.95][idx]+.22*k*sin(5*pi*t))
        e.keyframe_insert('rotation_euler',frame=f)
def aim(o):o.rotation_euler=(Vector((0,-.33,2.37))-o.location).to_track_quat('-Z','Y').to_euler()
b.ops.object.camera_add(location=(-10,-6.85,3.36))
scene.camera=b.context.object
aim(scene.camera)
scene.camera.data.type='ORTHO'
scene.camera.data.ortho_scale=3.38
for loc,power,size,color in [((-4,-5,7),395,5,(1,.913,.81)),((5,-4,4),268,4,(.86,.94,1)),((2,2,5),215,4,(1,.8,.56))]:
    b.ops.object.light_add(type='AREA',location=loc)
    lamp=b.context.object
    lamp.data.energy=power
    lamp.data.shape='DISK'
    lamp.data.size=size
    lamp.data.color=color
    aim(lamp)
scene.frame_set(1)
scene.render.filepath='//portraits/'
b.ops.wm.save_as_mainfile(filepath=os.path.abspath('tools/mascot/Booki.blend'),compress=True)
start,end=map(int,sys.argv[sys.argv.index('--')+1:])
for f in (range(1,121,24) if not start else range(start,end+1)):
    scene.frame_set(f)
    scene.render.filepath=os.path.abspath('tools/mascot/portraits/%02d.png'%f)
    b.ops.render.render(write_still=True)
