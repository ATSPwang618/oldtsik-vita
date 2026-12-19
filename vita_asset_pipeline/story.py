"""Strict offline compiler for the enumerated BlueGlassHD 2.2.1 subset.
No eval/exec; unsupported input fails with file/line. Local IR contains game text.
"""
from pathlib import Path
import ast,collections,hashlib,json,re,textwrap
HELPERS={'tsuki_bg','tsuki_cg','tsuki_word_bg','tsuki_solid','tsuki_ld','tsuki_cl','tsuki_monocro','tsuki_play_bgm','tsuki_play_se','tsuki_play_ambient','tsuki_stop_wave','tsuki_stop_sfx','tsuki_reset_run_state','tsuki_flash','tsuki_cinematic_pulse','tsuki_clear_stage'}
QUERIES={'can_enter_hisui_unlocked','can_enter_cleared_branch','can_enter_far_side','can_enter_kohaku','can_enter_ark_good','is_tsukishoku_unlocked','get_cleared_endings_count','max','min','int','tsuki_format_save_name','get_flowchart_node'}
class CompileError(ValueError):pass

def literal(v):return {'kind':'literal','value':v}
def expr(node):
 if isinstance(node,ast.Constant): return literal(node.value)
 if isinstance(node,ast.Name):return {'kind':'variable','name':node.id}
 if isinstance(node,ast.Attribute) and isinstance(node.value,ast.Name) and node.value.id=='persistent':return {'kind':'variable','name':'persistent.'+node.attr}
 if isinstance(node,ast.UnaryOp) and isinstance(node.op,(ast.Not,ast.USub)):
  return {'kind':'unary','op':'not' if isinstance(node.op,ast.Not) else 'neg','value':expr(node.operand)}
 if isinstance(node,ast.BinOp) and isinstance(node.op,(ast.Add,ast.Sub,ast.Mult,ast.Div)):
  return {'kind':'binary','op':{ast.Add:'add',ast.Sub:'sub',ast.Mult:'mul',ast.Div:'div'}[type(node.op)],'left':expr(node.left),'right':expr(node.right)}
 if isinstance(node,ast.BoolOp):
  result=expr(node.values[0])
  for value in node.values[1:]:result={'kind':'binary','op':'and' if isinstance(node.op,ast.And) else 'or','left':result,'right':expr(value)}
  return result
 if isinstance(node,ast.Compare) and len(node.ops)==1 and isinstance(node.ops[0],(ast.Eq,ast.NotEq,ast.Gt,ast.GtE,ast.Lt,ast.LtE)):
  return {'kind':'compare','op':{ast.Eq:'eq',ast.NotEq:'ne',ast.Gt:'gt',ast.GtE:'ge',ast.Lt:'lt',ast.LtE:'le'}[type(node.ops[0])],'left':expr(node.left),'right':expr(node.comparators[0])}
 if isinstance(node,ast.Call) and isinstance(node.func,ast.Name) and node.func.id in QUERIES and not node.keywords:
  return {'kind':'query','name':node.func.id,'args':[expr(a) for a in node.args]}
 raise CompileError('unsupported expression: '+ast.unparse(node))

class Compiler:
 def __init__(self):self.ops=[];self.labels={};self.fixups=[];self.file='';self.line=0
 def fail(self,msg):raise CompileError(f'{self.file}:{self.line}: {msg}')
 def emit(self,kind,**kw):
  self.ops.append({'file':self.file,'line':self.line,'op':{'kind':kind,**kw}});return len(self.ops)-1
 def expression(self,text):
  try:return expr(ast.parse(text,mode='eval').body)
  except (SyntaxError,CompileError) as e:self.fail(str(e))
 def compile_sources(self,sources,defaults=None,metadata=None):
  identity=hashlib.sha256(Path(__file__).read_bytes())
  for name,source in sources.items():
   self.file=name;identity.update(name.encode());identity.update(source.encode())
   self.lines=[(len(l)-len(l.lstrip()),l.strip(),i) for i,l in enumerate(source.splitlines(),1) if l.strip() and not l.lstrip().startswith('#')]
   self.index=0;self.block(0)
  for i,name in self.fixups:
   if name not in self.labels:
    rec=self.ops[i];raise CompileError(f"{rec['file']}:{rec['line']}: missing label {name}")
   self.ops[i]['op']['target']=self.labels[name]
  identity.update(json.dumps(defaults or {},sort_keys=True,default=lambda v:sorted(v) if isinstance(v,set) else str(v)).encode())
  identity.update(json.dumps(metadata or {},sort_keys=True,default=lambda v:sorted(v) if isinstance(v,set) else str(v)).encode())
  self.emit('end')
  return {'version':1,'source_id':identity.hexdigest(),'labels':self.labels,'defaults':defaults or {},'ops':self.ops,'metadata':metadata or {}}
 def child(self,parent):
  if self.index>=len(self.lines) or self.lines[self.index][0]<=parent:self.fail('expected indented block')
  self.block(self.lines[self.index][0])
 def block(self,indent):
  while self.index<len(self.lines):
   level,s,self.line=self.lines[self.index]
   if level<indent:return
   if level>indent:self.fail('unexpected indentation')
   self.index+=1
   if s.startswith('label ') and s.endswith(':'):
    name=s[6:-1]
    if not re.fullmatch(r'\w+',name) or name in self.labels:self.fail('invalid/duplicate label '+name)
    self.labels[name]=len(self.ops);self.emit('label',name=name);self.child(level)
   elif s.startswith('n '):
    try:text=ast.literal_eval(s[2:])
    except (ValueError,SyntaxError):self.fail('invalid dialogue string')
    if not isinstance(text,str):self.fail('dialogue must be a string')
    for tag in re.findall(r'\{([^}]+)\}',text):
     if not re.fullmatch(r'(?:color=#[0-9A-Fa-f]{6}|/color|vspace=\d+|w(?:=[0-9.]+)?)',tag):self.fail('unsupported text tag '+tag)
    self.emit('text',text=text)
   elif s=='nvl clear':self.emit('clear_page')
   elif s.startswith('$ '):self.python(s[2:])
   elif s.startswith(('call ','jump ')):
    name=s.split()[1]
    if name in ('tsuki_left_phase','tsuki_right_phase','tsuki_center_phase'):
     if not s.startswith('call '):self.fail('phase must be called')
     side='left' if 'left' in name else 'right'
     self.emit('clear_page')
     self.emit('command',name='native_phase_show',args=[literal(side)],kwargs={})
     self.emit('wait',seconds=literal(2.2))
     self.emit('command',name='native_phase_hide',args=[],kwargs={})
     self.emit('command',name='tsuki_solid',args=[literal('#000000'),literal('crossfade_fst')],kwargs={})
     self.emit('wait',seconds=literal(0.35))
    else:self.fixups.append((self.emit('call' if s.startswith('call ') else 'jump',target=0),name))
   elif s=='return':self.emit('return')
   elif s=='pause':self.emit('wait',seconds=None)
   elif s.startswith('pause '):self.emit('wait',seconds=self.expression(s[6:]))
   elif s.startswith('stop '):
    m=re.fullmatch(r'stop (music|ambient)(?: fadeout ([\d.]+))?',s)
    if not m:self.fail('unsupported audio statement '+s)
    self.emit('command',name='stop_'+m[1],args=[literal(float(m[2] or 0))],kwargs={})
   elif s in ('with vpunch','with hpunch'):self.emit('command',name=s[5:],args=[],kwargs={})
   elif s.startswith('if ') and s.endswith(':'):
    branch=self.emit('branch',condition=self.expression(s[3:-1]),target=0);self.child(level)
    if self.index<len(self.lines) and self.lines[self.index][0]==level and self.lines[self.index][1]=='else:':
     jump=self.emit('jump',target=0);self.ops[branch]['op']['target']=len(self.ops);self.index+=1;self.child(level);self.ops[jump]['op']['target']=len(self.ops)
    else:self.ops[branch]['op']['target']=len(self.ops)
   elif s=='menu:':self.menu(level)
   else:self.fail('unsupported statement '+s)
 def menu(self,level):
  idx=self.emit('choice',items=[]);jumps=[]
  if self.index>=len(self.lines):self.fail('empty menu')
  child_indent=self.lines[self.index][0]
  if child_indent<=level:self.fail('empty menu')
  while self.index<len(self.lines) and self.lines[self.index][0]==child_indent:
   _,s,self.line=self.lines[self.index];self.index+=1
   m=re.fullmatch(r'("(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)*\')(?: if (.*))?:',s)
   if not m:self.fail('unsupported menu item '+s)
   item={'caption':ast.literal_eval(m[1]),'target':len(self.ops),'condition':self.expression(m[2]) if m[2] else None}
   self.ops[idx]['op']['items'].append(item);self.child(child_indent);jumps.append(self.emit('jump',target=0))
  for jump in jumps:self.ops[jump]['op']['target']=len(self.ops)
 def python(self,s):
  try:
   nodes=ast.parse(s).body
   if len(nodes)!=1:self.fail("multiple Python statements unsupported")
   n=nodes[0]
  except SyntaxError as e:self.fail(str(e))
  if isinstance(n,(ast.Assign,ast.AugAssign)):
   target=n.targets[0] if isinstance(n,ast.Assign) else n.target
   if isinstance(n,ast.Assign) and len(n.targets)!=1:self.fail('multiple assignment unsupported')
   variable=expr(target)
   if variable['kind']!='variable':self.fail('unsupported assignment target')
   value=expr(n.value)
   if isinstance(n,ast.AugAssign):
    if not isinstance(n.op,(ast.Add,ast.Sub)):self.fail('unsupported update')
    value={'kind':'binary','op':'add' if isinstance(n.op,ast.Add) else 'sub','left':variable,'right':value}
   self.emit('set',name=variable['name'],value=value);return
  if isinstance(n,ast.Expr) and isinstance(n.value,ast.Call):
   call=n.value;name=ast.unparse(call.func)
   if name=='renpy.pause':
    if len(call.args)!=1 or call.keywords:self.fail('unsupported pause')
    self.emit('wait',seconds=expr(call.args[0]));return
   if name=='renpy.set_return_stack' and len(call.args)==1 and isinstance(call.args[0],ast.List) and not call.args[0].elts:
    self.emit('clear_stack');return
   if name in HELPERS:
    arities={'tsuki_bg':(1,2),'tsuki_cg':(1,2),'tsuki_word_bg':(1,2),'tsuki_solid':(1,2),'tsuki_ld':(2,3),'tsuki_cl':(1,2),'tsuki_monocro':(1,2),'tsuki_play_bgm':(1,2),'tsuki_play_se':(1,1),'tsuki_play_ambient':(1,2),'tsuki_stop_wave':(0,1),'tsuki_stop_sfx':(0,0),'tsuki_reset_run_state':(0,0),'tsuki_flash':(1,1),'tsuki_cinematic_pulse':(1,1),'tsuki_clear_stage':(0,0)}
    lo,hi=arities[name]
    if not lo<=len(call.args)<=hi or call.keywords:self.fail('unsupported argument count/keywords for '+name)
    if any(k.arg is None for k in call.keywords):self.fail('unsupported kwargs')
    self.emit('command',name=name,args=[expr(a) for a in call.args],kwargs={k.arg:expr(k.value) for k in call.keywords});return
  self.fail('unsupported Python '+s)

def data_assignments(path):
 """Read literal data declarations without executing any source code."""
 s=path.read_text(encoding='utf-8'); blocks=[]
 for m in re.finditer(r'^init[^\n]* python:\s*\n',s,re.M):
  end=re.search(r'^\S',s[m.end():],re.M);block=s[m.end():m.end()+end.start()] if end else s[m.end():]
  blocks.append(textwrap.dedent(block))
 result={}
 for block in blocks:
  for node in ast.parse(block).body:
   if isinstance(node,ast.Assign) and len(node.targets)==1 and isinstance(node.targets[0],ast.Name):
    try:result[node.targets[0].id]=ast.literal_eval(node.value)
    except (ValueError,TypeError):pass
 return result

def compile_game(game):
 sources={};defaults={}
 for filename in ('core/story_variables.rpy','core/engine_state.rpy'):
  for line in (game/filename).read_text(encoding='utf-8').splitlines():
   m=re.match(r'default ([\w.]+) = (.*)',line)
   if m:
    try:defaults[m[1]]=ast.literal_eval(m[2].split(' #')[0])
    except (SyntaxError,ValueError):pass
 defaults.update({'quick_menu':True,'persistent.enable_cinematic_motion':True,'persistent.enable_ambient_lighting':True,'persistent.unlock_all_routes':False,'persistent.execution_cnt':0,'persistent.nvl_font_size':24})
 for p in sorted((game/'story').glob('*.rpy')):sources[p.relative_to(game).as_posix()]=p.read_text(encoding='utf-8')
 s=(game/'script.rpy').read_text(encoding='utf-8');sources['script.rpy']=s[s.index('label start:'):]
 chart=data_assignments(game/'ui/flowchart.rpy');gallery=data_assignments(game/'ui/gallery.rpy');music=data_assignments(game/'ui/music_room.rpy')
 metadata={k:v for mapping in (chart,gallery,music) for k,v in mapping.items() if k in ('FLOWCHART_NODES','FC_NODES','GALLERY_DATA','GALLERY_CAT_META','OST_TRACKS','FC_EDGE_LIST','FC_EDGES','FC_ROUTE_META','FC_MASTER_EDGES','FC_EN_DETAILS','FC_MASTER_DAYS_EN')}
 return Compiler().compile_sources(sources,defaults,metadata)

# The released pack used a compiler/source-byte hash. Preserve that ID only if
# the full persisted IR (including instruction positions and metadata) matches.
LEGACY_STORY_IDS = {
 'c9b4705a8401017db7ec8183353f51fd3e92fd5b40528c92f50433743be19197':
 'fe849b59093a2b8634c08e92bba5ede7b8476fdc0b5b912cc9331af82e0804fc',
}

def stamp_story_id(program):
 payload = {key: value for key, value in program.items() if key != 'source_id'}
 # Normalize numeric metadata keys to the exact strings persisted by JSON.
 canonical = json.dumps(json.loads(json.dumps(payload)), ensure_ascii=False, sort_keys=True, separators=(',', ':'))
 fingerprint = hashlib.sha256(canonical.encode('utf-8')).hexdigest()
 program['source_id'] = LEGACY_STORY_IDS.get(fingerprint, fingerprint)
