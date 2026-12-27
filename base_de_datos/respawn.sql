-- RESPAWN: base de datos completa, en un solo archivo.
-- Sirve para actualizar la que ya tienes o para crear una nueva. No borra mensajes, usuarios ni servidores.
-- Uso: Supabase > SQL Editor > pegar TODO > Run. Se puede repetir sin problema.
-- Sustituye a: base_de_datos.sql, mejoras.sql, mejoras2.sql, servidores.sql y llamadas.sql
begin;

-- ============================================================
-- 1. Base: perfiles, amigos, servidores y mensajes
-- ============================================================
create table if not exists public.profiles(
  id uuid primary key references auth.users on delete cascade,
  username text unique not null check (username ~ '^[a-z0-9_]{3,20}$'),
  color text not null default '#7c5cff' check (color ~ '^#[0-9a-fA-F]{6}$'),
  bio text not null default '' check (char_length(bio) <= 80)
);
create table if not exists public.friendships(
  id bigint generated always as identity primary key,
  requester uuid not null references public.profiles on delete cascade,
  addressee uuid not null references public.profiles on delete cascade,
  accepted boolean not null default false,
  check (requester <> addressee)
);
create unique index if not exists friendship_pair on public.friendships(least(requester,addressee), greatest(requester,addressee));
create table if not exists public.servers(
  id uuid primary key default gen_random_uuid(),
  name text not null check (char_length(name) between 1 and 40),
  owner uuid not null references public.profiles on delete cascade,
  invite text not null unique default substr(replace(gen_random_uuid()::text,'-',''),1,10)
);
create table if not exists public.members(
  server_id uuid references public.servers on delete cascade,
  user_id uuid references public.profiles on delete cascade,
  primary key(server_id,user_id)
);
create table if not exists public.channels(
  id uuid primary key default gen_random_uuid(),
  server_id uuid references public.servers on delete cascade,
  name text not null check (char_length(name) between 1 and 30),
  dm_a uuid references public.profiles on delete cascade,
  dm_b uuid references public.profiles on delete cascade,
  unique(dm_a,dm_b),
  check ((server_id is not null and dm_a is null and dm_b is null) or (server_id is null and dm_a < dm_b))
);
create table if not exists public.messages(
  id bigint generated always as identity primary key,
  channel_id uuid not null references public.channels on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles on delete cascade,
  content text not null check (char_length(content) between 1 and 2000),
  created_at timestamptz not null default now()
);
create index if not exists messages_channel_id_id_idx on public.messages(channel_id,id desc);

create or replace function public.on_signup() returns trigger language plpgsql security definer set search_path='' as $$
begin
  insert into public.profiles(id,username) values(new.id, lower(new.raw_user_meta_data->>'username'));
  return new;
end $$;
drop trigger if exists on_signup on auth.users;
create trigger on_signup after insert on auth.users for each row execute function public.on_signup();

create or replace function public.is_member(s uuid) returns boolean language sql security definer stable set search_path='' as
$$ select exists(select 1 from public.members where server_id=s and user_id=auth.uid()) $$;
create or replace function public.can_see(c uuid) returns boolean language sql security definer stable set search_path='' as
$$ select exists(select 1 from public.channels ch where ch.id=c and
   (auth.uid() in (ch.dm_a,ch.dm_b) or public.is_member(ch.server_id))) $$;

create or replace function public.create_server(n text) returns uuid language plpgsql security definer set search_path='' as $$
declare s uuid;
begin
  if auth.uid() is null then raise exception 'sin sesión'; end if;
  insert into public.servers(name,owner) values(n,auth.uid()) returning id into s;
  insert into public.members values(s,auth.uid());
  insert into public.channels(server_id,name) values(s,'general');
  return s;
end $$;
create or replace function public.join_server(code text) returns uuid language plpgsql security definer set search_path='' as $$
declare s uuid;
begin
  if auth.uid() is null then raise exception 'sin sesión'; end if;
  select id into s from public.servers where invite=code;
  if s is null then raise exception 'Código no válido'; end if;
  insert into public.members values(s,auth.uid()) on conflict do nothing;
  return s;
end $$;
create or replace function public.open_dm(friend uuid) returns uuid language plpgsql security definer set search_path='' as $$
declare a uuid := least(auth.uid(),friend); b uuid := greatest(auth.uid(),friend); c uuid;
begin
  if not exists(select 1 from public.friendships where accepted and
     ((requester=auth.uid() and addressee=friend) or (addressee=auth.uid() and requester=friend)))
  then raise exception 'Aún no sois amigos'; end if;
  insert into public.channels(name,dm_a,dm_b) values('dm',a,b) on conflict (dm_a,dm_b) do nothing;
  select id into c from public.channels where dm_a=a and dm_b=b;
  return c;
end $$;

alter table public.profiles enable row level security;
alter table public.friendships enable row level security;
alter table public.servers enable row level security;
alter table public.members enable row level security;
alter table public.channels enable row level security;
alter table public.messages enable row level security;

drop policy if exists p1 on public.profiles;
create policy p1 on public.profiles for select to authenticated using (true);
drop policy if exists p2 on public.profiles;
create policy p2 on public.profiles for update to authenticated using (id=auth.uid()) with check (id=auth.uid());
drop policy if exists f1 on public.friendships;
create policy f1 on public.friendships for select to authenticated using (auth.uid() in (requester,addressee));
drop policy if exists f2 on public.friendships;
create policy f2 on public.friendships for insert to authenticated with check (requester=auth.uid() and not accepted);
drop policy if exists f3 on public.friendships;
create policy f3 on public.friendships for update to authenticated using (addressee=auth.uid()) with check (addressee=auth.uid());
drop policy if exists f4 on public.friendships;
create policy f4 on public.friendships for delete to authenticated using (auth.uid() in (requester,addressee));
-- el destinatario solo puede cambiar "accepted"
revoke update on public.friendships from authenticated, anon;
grant update(accepted) on public.friendships to authenticated;
drop policy if exists s1 on public.servers;
create policy s1 on public.servers for select to authenticated using (public.is_member(id));
drop policy if exists m1 on public.members;
create policy m1 on public.members for select to authenticated using (public.is_member(server_id));
drop policy if exists m2 on public.members;
create policy m2 on public.members for delete to authenticated using (user_id=auth.uid());
drop policy if exists c1 on public.channels;
create policy c1 on public.channels for select to authenticated using (auth.uid() in (dm_a,dm_b) or public.is_member(server_id));
drop policy if exists c2 on public.channels;
create policy c2 on public.channels for insert to authenticated with check
  (dm_a is null and exists(select 1 from public.servers s where s.id=server_id and s.owner=auth.uid()));
drop policy if exists x1 on public.messages;
create policy x1 on public.messages for select to authenticated using (public.can_see(channel_id));
drop policy if exists x2 on public.messages;
create policy x2 on public.messages for insert to authenticated with check (user_id=auth.uid() and public.can_see(channel_id));
drop policy if exists x3 on public.messages;
create policy x3 on public.messages for delete to authenticated using (user_id=auth.uid());

-- ============================================================
-- 2. Perfiles con foto, archivos y edición
-- ============================================================
alter table public.profiles
  add column if not exists display_name text not null default '' check (char_length(display_name)<=30),
  add column if not exists banner_color text not null default '#7c5cff' check (banner_color ~ '^#[0-9a-fA-F]{6}$'),
  add column if not exists status text not null default 'online' check (status in ('online','ausente','ocupado','invisible')),
  add column if not exists frame text not null default 'ninguno' check (frame in ('ninguno','neon','fuego','arcoiris')),
  add column if not exists avatar_path text check (avatar_path like id::text||'/%'),
  add column if not exists banner_path text check (banner_path like id::text||'/%');
alter table public.profiles drop constraint if exists profiles_bio_check;
alter table public.profiles add constraint profiles_bio_check check (char_length(bio)<=200);

alter table public.messages
  add column if not exists file_path text,
  add column if not exists file_name text check (char_length(file_name)<=200),
  add column if not exists file_type text check (char_length(file_type)<=100),
  add column if not exists file_size bigint,
  add column if not exists edited_at timestamptz;
alter table public.messages drop constraint if exists messages_content_check;
alter table public.messages add constraint messages_content_check
  check (char_length(content)<=2000 and (content<>'' or file_path is not null));
alter table public.messages drop constraint if exists messages_file_check;
alter table public.messages add constraint messages_file_check
  check (file_path is null or file_path like channel_id::text||'/'||user_id::text||'/%');

revoke update on public.messages from authenticated, anon;
grant update(content,edited_at) on public.messages to authenticated;
drop policy if exists x4 on public.messages;
create policy x4 on public.messages for update to authenticated
  using (user_id=auth.uid() and public.can_see(channel_id)) with check (user_id=auth.uid());
drop policy if exists s2 on public.servers;
create policy s2 on public.servers for delete to authenticated using (owner=auth.uid());

-- "archivos" es privado (solo quien está en el chat); "perfiles" es público (avatares y portadas)
insert into storage.buckets(id,name,public,file_size_limit) values('archivos','archivos',false,52428800) on conflict (id) do nothing;
insert into storage.buckets(id,name,public,file_size_limit,allowed_mime_types)
  values('perfiles','perfiles',true,3145728,array['image/png','image/jpeg','image/gif','image/webp']) on conflict (id) do nothing;

drop policy if exists r_ver on storage.objects;
create policy r_ver on storage.objects for select to authenticated
  using (bucket_id='archivos' and public.can_see(((storage.foldername(name))[1])::uuid));
drop policy if exists r_subir on storage.objects;
create policy r_subir on storage.objects for insert to authenticated with check
  (bucket_id='archivos' and (storage.foldername(name))[2]=auth.uid()::text and public.can_see(((storage.foldername(name))[1])::uuid));
drop policy if exists r_borrar on storage.objects;
create policy r_borrar on storage.objects for delete to authenticated
  using (bucket_id='archivos' and (storage.foldername(name))[2]=auth.uid()::text);
drop policy if exists r_perfil on storage.objects;
create policy r_perfil on storage.objects for all to authenticated
  using (bucket_id='perfiles' and (storage.foldername(name))[1]=auth.uid()::text)
  with check (bucket_id='perfiles' and (storage.foldername(name))[1]=auth.uid()::text);

-- ============================================================
-- 3. Roles, categorías, canales privados y moderación
-- ============================================================
alter table public.servers
  add column if not exists description text not null default '' check (char_length(description)<=200),
  add column if not exists icon_path text check (char_length(icon_path)<=200);

create table if not exists public.roles(
  id uuid primary key default gen_random_uuid(),
  server_id uuid not null references public.servers on delete cascade,
  name text not null check (char_length(name) between 1 and 30),
  color text not null default '#99aab5' check (color ~ '^#[0-9a-fA-F]{6}$'),
  position int not null default 1 check (position between 1 and 999),
  p_server boolean not null default false,
  p_channels boolean not null default false,
  p_roles boolean not null default false,
  p_messages boolean not null default false,
  p_kick boolean not null default false,
  p_ban boolean not null default false,
  unique(id,server_id)
);
create table if not exists public.member_roles(
  server_id uuid not null, user_id uuid not null, role_id uuid not null,
  primary key(user_id,role_id),
  foreign key(server_id,user_id) references public.members(server_id,user_id) on delete cascade,
  foreign key(role_id,server_id) references public.roles(id,server_id) on delete cascade
);
create table if not exists public.categories(
  id uuid primary key default gen_random_uuid(),
  server_id uuid not null references public.servers on delete cascade,
  name text not null check (char_length(name) between 1 and 30),
  position int not null default 0,
  unique(id,server_id)
);
alter table public.channels
  add column if not exists category_id uuid,
  add column if not exists topic text not null default '' check (char_length(topic)<=200),
  add column if not exists position int not null default 0,
  add column if not exists private boolean not null default false,
  add column if not exists readonly boolean not null default false;
alter table public.channels drop constraint if exists channels_category_fk;
alter table public.channels add constraint channels_category_fk foreign key(category_id,server_id)
  references public.categories(id,server_id) on delete set null (category_id);
create table if not exists public.channel_roles(
  channel_id uuid references public.channels on delete cascade,
  role_id uuid references public.roles on delete cascade,
  primary key(channel_id,role_id)
);
create table if not exists public.bans(
  server_id uuid references public.servers on delete cascade,
  user_id uuid references public.profiles on delete cascade,
  primary key(server_id,user_id)
);
alter table public.messages add column if not exists pinned boolean not null default false;

-- Rango: el dueño está por encima de todos
create or replace function public.top_role(s uuid,u uuid) returns int language sql security definer stable set search_path='' as $$
  select case when exists(select 1 from public.servers where id=s and owner=u) then 1000000
  else coalesce((select max(r.position) from public.member_roles m join public.roles r on r.id=m.role_id where m.server_id=s and m.user_id=u),0) end $$;
create or replace function public.has_perm(s uuid,p text) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.servers where id=s and owner=auth.uid())
  or exists(select 1 from public.member_roles m join public.roles r on r.id=m.role_id
    where m.server_id=s and m.user_id=auth.uid() and case p
      when 'server' then r.p_server when 'channels' then r.p_channels when 'roles' then r.p_roles
      when 'messages' then r.p_messages when 'kick' then r.p_kick when 'ban' then r.p_ban else false end) $$;
create or replace function public.see_channel(s uuid,c uuid,priv boolean) returns boolean language sql security definer stable set search_path='' as $$
  select public.is_member(s) and (not priv or public.has_perm(s,'channels') or exists(
    select 1 from public.channel_roles cr join public.member_roles m on m.role_id=cr.role_id
    where cr.channel_id=c and m.user_id=auth.uid())) $$;
create or replace function public.can_see(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.channels ch where ch.id=c and
    (auth.uid() in (ch.dm_a,ch.dm_b) or public.see_channel(ch.server_id,ch.id,ch.private))) $$;
create or replace function public.can_write(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c
    and (not ch.readonly or public.has_perm(ch.server_id,'messages'))) $$;
create or replace function public.can_moderate(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c and public.has_perm(ch.server_id,'messages')) $$;

create or replace function public.join_server(code text) returns uuid language plpgsql security definer set search_path='' as $$
declare s uuid;
begin
  if auth.uid() is null then raise exception 'sin sesión'; end if;
  select id into s from public.servers where invite=code;
  if s is null then raise exception 'Código no válido'; end if;
  if exists(select 1 from public.bans where server_id=s and user_id=auth.uid()) then raise exception 'Estás baneado de este servidor'; end if;
  insert into public.members values(s,auth.uid()) on conflict do nothing;
  return s;
end $$;
create or replace function public.ban_member(s uuid,u uuid) returns void language plpgsql security definer set search_path='' as $$
begin
  if not coalesce(public.has_perm(s,'ban') and public.top_role(s,u)<public.top_role(s,auth.uid()),false)
    then raise exception 'No tienes permiso'; end if;
  insert into public.bans values(s,u) on conflict do nothing;
  delete from public.members where server_id=s and user_id=u;
end $$;
create or replace function public.new_invite(s uuid) returns text language plpgsql security definer set search_path='' as $$
declare c text := substr(replace(gen_random_uuid()::text,'-',''),1,10);
begin
  if not coalesce(public.has_perm(s,'server'),false) then raise exception 'No tienes permiso'; end if;
  update public.servers set invite=c where id=s; return c;
end $$;
create or replace function public.pin_message(m bigint,v boolean) returns void language plpgsql security definer set search_path='' as $$
begin
  if not coalesce((select public.can_moderate(channel_id) from public.messages where id=m),false) then raise exception 'No tienes permiso'; end if;
  update public.messages set pinned=v where id=m;
end $$;

alter table public.roles enable row level security;
alter table public.member_roles enable row level security;
alter table public.categories enable row level security;
alter table public.channel_roles enable row level security;
alter table public.bans enable row level security;
grant select,insert,update,delete on public.roles,public.member_roles,public.categories,public.channel_roles,public.bans to authenticated;

drop policy if exists s3 on public.servers;
create policy s3 on public.servers for update to authenticated using (public.has_perm(id,'server')) with check (public.has_perm(id,'server'));
revoke update on public.servers from authenticated, anon;
grant update(name,description,icon_path) on public.servers to authenticated;

-- Nadie puede crear o dar un rol igual o superior al suyo, ni permisos que no tenga
drop policy if exists ro1 on public.roles;
create policy ro1 on public.roles for select to authenticated using (public.is_member(server_id));
drop policy if exists ro2 on public.roles;
create policy ro2 on public.roles for all to authenticated
  using (public.has_perm(server_id,'roles') and position<public.top_role(server_id,auth.uid()))
  with check (public.has_perm(server_id,'roles') and position<public.top_role(server_id,auth.uid())
    and (not p_server or public.has_perm(server_id,'server')) and (not p_channels or public.has_perm(server_id,'channels'))
    and (not p_messages or public.has_perm(server_id,'messages')) and (not p_kick or public.has_perm(server_id,'kick'))
    and (not p_ban or public.has_perm(server_id,'ban')));
drop policy if exists mr1 on public.member_roles;
create policy mr1 on public.member_roles for select to authenticated using (public.is_member(server_id));
drop policy if exists mr2 on public.member_roles;
create policy mr2 on public.member_roles for all to authenticated
  using (public.has_perm(server_id,'roles') and exists(select 1 from public.roles r where r.id=role_id and r.position<public.top_role(r.server_id,auth.uid())))
  with check (public.has_perm(server_id,'roles') and exists(select 1 from public.roles r where r.id=role_id and r.position<public.top_role(r.server_id,auth.uid())));

drop policy if exists ca1 on public.categories;
create policy ca1 on public.categories for select to authenticated using (public.is_member(server_id));
drop policy if exists ca2 on public.categories;
create policy ca2 on public.categories for all to authenticated using (public.has_perm(server_id,'channels')) with check (public.has_perm(server_id,'channels'));

drop policy if exists c1 on public.channels;
create policy c1 on public.channels for select to authenticated using (auth.uid() in (dm_a,dm_b) or public.see_channel(server_id,id,private));
drop policy if exists c2 on public.channels;
create policy c2 on public.channels for insert to authenticated with check (dm_a is null and public.has_perm(server_id,'channels'));
drop policy if exists c3 on public.channels;
create policy c3 on public.channels for update to authenticated using (public.has_perm(server_id,'channels')) with check (public.has_perm(server_id,'channels'));
drop policy if exists c4 on public.channels;
create policy c4 on public.channels for delete to authenticated using (public.has_perm(server_id,'channels'));
revoke update on public.channels from authenticated, anon;
grant update(name,topic,category_id,position,private,readonly) on public.channels to authenticated;

drop policy if exists cr1 on public.channel_roles;
create policy cr1 on public.channel_roles for select to authenticated using (public.can_see(channel_id));
drop policy if exists cr2 on public.channel_roles;
create policy cr2 on public.channel_roles for all to authenticated
  using (exists(select 1 from public.channels c where c.id=channel_id and public.has_perm(c.server_id,'channels')))
  with check (exists(select 1 from public.channels c join public.roles r on r.server_id=c.server_id
    where c.id=channel_id and r.id=role_id and public.has_perm(c.server_id,'channels')));

drop policy if exists m2 on public.members;
create policy m2 on public.members for delete to authenticated using (
  (user_id=auth.uid() and public.top_role(server_id,user_id)<1000000)
  or (public.has_perm(server_id,'kick') and public.top_role(server_id,user_id)<public.top_role(server_id,auth.uid())));
drop policy if exists b1 on public.bans;
create policy b1 on public.bans for select to authenticated using (public.has_perm(server_id,'ban'));
drop policy if exists b2 on public.bans;
create policy b2 on public.bans for delete to authenticated using (public.has_perm(server_id,'ban'));

drop policy if exists x2 on public.messages;
create policy x2 on public.messages for insert to authenticated with check (user_id=auth.uid() and public.can_write(channel_id) and not pinned);
drop policy if exists x3 on public.messages;
create policy x3 on public.messages for delete to authenticated using ((user_id=auth.uid() and public.can_see(channel_id)) or public.can_moderate(channel_id));

do $$ declare t text; begin
  foreach t in array array['channels','categories','members','roles','member_roles','channel_roles'] loop
    if not exists(select 1 from pg_publication_tables where pubname='supabase_realtime' and schemaname='public' and tablename=t)
    then execute format('alter publication supabase_realtime add table public.%I',t); end if;
  end loop;
end $$;

-- ============================================================
-- 4. Seguridad, reacciones y bloqueos
-- ============================================================
-- La fecha, el autor y las marcas las pone la base de datos, no quien envía
revoke insert on public.messages from authenticated, anon;
grant insert(channel_id,content,file_path,file_name,file_type,file_size) on public.messages to authenticated;
revoke update on public.profiles from authenticated, anon;
grant update(display_name,bio,color,banner_color,status,frame,avatar_path,banner_path) on public.profiles to authenticated;

create index if not exists messages_autor on public.messages(user_id,created_at desc);
create index if not exists channels_servidor on public.channels(server_id);
create index if not exists members_usuario on public.members(user_id);
create index if not exists member_roles_servidor on public.member_roles(server_id);
create index if not exists friendships_destino on public.friendships(addressee);

-- Bloqueos: solo los ve quien bloquea
create table if not exists public.blocks(
  user_id uuid not null default auth.uid() references public.profiles on delete cascade,
  blocked uuid not null references public.profiles on delete cascade,
  primary key(user_id,blocked), check(user_id<>blocked)
);
create index if not exists blocks_bloqueado on public.blocks(blocked);
alter table public.blocks enable row level security;
revoke all on public.blocks from anon, authenticated;
grant select,insert,delete on public.blocks to authenticated;
drop policy if exists bl1 on public.blocks;
create policy bl1 on public.blocks for all to authenticated using (user_id=auth.uid()) with check (user_id=auth.uid());

create or replace function public.on_block() returns trigger language plpgsql security definer set search_path='' as $$
begin
  delete from public.friendships where (requester=new.user_id and addressee=new.blocked) or (requester=new.blocked and addressee=new.user_id);
  return new;
end $$;
drop trigger if exists on_block on public.blocks;
create trigger on_block after insert on public.blocks for each row execute function public.on_block();

create or replace function public.can_befriend(u uuid) returns boolean language sql security definer stable set search_path='' as $$
  select not exists(select 1 from public.blocks where (user_id=auth.uid() and blocked=u) or (user_id=u and blocked=auth.uid())) $$;
drop policy if exists f2 on public.friendships;
create policy f2 on public.friendships for insert to authenticated with check (requester=auth.uid() and not accepted and public.can_befriend(addressee));

-- En un chat privado solo se puede escribir mientras seáis amigos
create or replace function public.can_write(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c and case
    when ch.server_id is null then exists(select 1 from public.friendships f where f.accepted
      and least(f.requester,f.addressee)=ch.dm_a and greatest(f.requester,f.addressee)=ch.dm_b)
    else not ch.readonly or public.has_perm(ch.server_id,'messages') end) $$;
-- Hablar en una llamada: ver el canal y, si es privado entre dos, seguir siendo amigos
create or replace function public.can_call(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c and (ch.server_id is not null or public.can_write(c))) $$;

-- Marca de «editado» obligatoria (salvo el estado de las llamadas) y límite contra el spam
create or replace function public.on_message() returns trigger language plpgsql security definer set search_path='' as $$
begin
  if tg_op='UPDATE' then
    if new.content is distinct from old.content then
      new.edited_at := case when old.content like '📞 %' and new.content like '📞 %' then old.edited_at else now() end;
    else new.edited_at := old.edited_at; end if;
  elsif (select count(*) from public.messages where user_id=new.user_id and created_at>now()-interval '10 seconds')>=25 then
    raise exception 'Vas demasiado rápido. Espera unos segundos';
  end if;
  return new;
end $$;
drop trigger if exists on_message on public.messages;
create trigger on_message before insert or update on public.messages for each row execute function public.on_message();

-- Reacciones
create table if not exists public.reactions(
  id bigint generated always as identity primary key,
  message_id bigint not null references public.messages on delete cascade,
  channel_id uuid not null references public.channels on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles on delete cascade,
  emoji text not null check (char_length(emoji) between 1 and 12 and emoji !~ '[[:alnum:][:space:]<>&"]'),
  unique(message_id,user_id,emoji)
);
create index if not exists reactions_canal on public.reactions(channel_id);
alter table public.reactions enable row level security;
revoke all on public.reactions from anon, authenticated;
grant select,delete on public.reactions to authenticated;
grant insert(message_id,channel_id,emoji) on public.reactions to authenticated;
create or replace function public.can_react(m bigint,c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.messages where id=m and channel_id=c)
    and (select count(*) from public.reactions where message_id=m and user_id=auth.uid())<10 $$;
drop policy if exists re1 on public.reactions;
create policy re1 on public.reactions for select to authenticated using (public.can_see(channel_id));
drop policy if exists re2 on public.reactions;
create policy re2 on public.reactions for insert to authenticated with check (user_id=auth.uid() and public.can_react(message_id,channel_id));
drop policy if exists re3 on public.reactions;
create policy re3 on public.reactions for delete to authenticated using (user_id=auth.uid());

-- Subir archivos exige poder escribir; un moderador puede borrar los adjuntos de su canal
drop policy if exists r_subir on storage.objects;
create policy r_subir on storage.objects for insert to authenticated with check
  (bucket_id='archivos' and (storage.foldername(name))[2]=auth.uid()::text and public.can_write(((storage.foldername(name))[1])::uuid));
drop policy if exists r_borrar on storage.objects;
create policy r_borrar on storage.objects for delete to authenticated
  using (bucket_id='archivos' and ((storage.foldername(name))[2]=auth.uid()::text or public.can_moderate(((storage.foldername(name))[1])::uuid)));

do $$ declare t text; begin
  foreach t in array array['messages','friendships','reactions'] loop
    if not exists(select 1 from pg_publication_tables where pubname='supabase_realtime' and schemaname='public' and tablename=t)
    then execute format('alter publication supabase_realtime add table public.%I',t); end if;
  end loop;
end $$;

commit;

-- ============================================================
-- 5. Llamadas: solo entra quien puede ver ese chat
-- (va aparte: si algo falla aquí, todo lo anterior ya está guardado)
-- ============================================================
drop policy if exists respawn_llamada_oir on realtime.messages;
drop policy if exists respawn_llamada_hablar on realtime.messages;
create policy respawn_llamada_oir on realtime.messages for select to authenticated using (
  case when realtime.topic() ~ '^llamada:[0-9a-f-]{36}$' and extension in ('broadcast','presence')
    then public.can_call(substr(realtime.topic(),9)::uuid) else false end);
create policy respawn_llamada_hablar on realtime.messages for insert to authenticated with check (
  case when realtime.topic() ~ '^llamada:[0-9a-f-]{36}$' and extension in ('broadcast','presence')
    then public.can_call(substr(realtime.topic(),9)::uuid) else false end);

begin;

-- Tipos de canal y modo lento
alter table public.channels
  add column if not exists kind text not null default 'texto' check (kind in ('texto','voz','anuncios')),
  add column if not exists slowmode int not null default 0 check (slowmode between 0 and 21600);
grant update(kind,slowmode) on public.channels to authenticated;
create or replace function public.on_channel() returns trigger language plpgsql set search_path='' as $$
begin
  if new.name like '🔊%' then new.kind := 'voz'; end if;
  return new;
end $$;
drop trigger if exists on_channel on public.channels;
create trigger on_channel before insert or update on public.channels for each row execute function public.on_channel();
update public.channels set kind='voz' where name like '🔊%' and kind<>'voz';

-- Rangos
alter table public.roles
  add column if not exists p_admin boolean not null default false,
  add column if not exists p_mute boolean not null default false,
  add column if not exists p_invite boolean not null default false,
  add column if not exists hoist boolean not null default true;
alter table public.servers add column if not exists invites_open boolean not null default true;
grant update(invites_open) on public.servers to authenticated;
alter table public.members add column if not exists muted_until timestamptz;
alter table public.members add column if not exists joined_at timestamptz;
alter table public.members alter column joined_at set default now();

create or replace function public.has_perm(s uuid,p text) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.servers where id=s and owner=auth.uid())
  or exists(select 1 from public.member_roles m join public.roles r on r.id=m.role_id
    where m.server_id=s and m.user_id=auth.uid() and (r.p_admin or case p
      when 'server' then r.p_server when 'channels' then r.p_channels when 'roles' then r.p_roles
      when 'messages' then r.p_messages when 'kick' then r.p_kick when 'ban' then r.p_ban
      when 'mute' then r.p_mute when 'invite' then r.p_invite else false end)) $$;
drop policy if exists ro2 on public.roles;
create policy ro2 on public.roles for all to authenticated
  using (public.has_perm(server_id,'roles') and position<public.top_role(server_id,auth.uid()))
  with check (public.has_perm(server_id,'roles') and position<public.top_role(server_id,auth.uid())
    and (not p_admin or public.has_perm(server_id,'admin'))
    and (not p_server or public.has_perm(server_id,'server')) and (not p_channels or public.has_perm(server_id,'channels'))
    and (not p_messages or public.has_perm(server_id,'messages')) and (not p_kick or public.has_perm(server_id,'kick'))
    and (not p_ban or public.has_perm(server_id,'ban')) and (not p_mute or public.has_perm(server_id,'mute'))
    and (not p_invite or public.has_perm(server_id,'invite')));

-- Silenciar
create or replace function public.is_muted(s uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.members where server_id=s and user_id=auth.uid() and muted_until>now()) $$;
create or replace function public.can_write(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c and case
    when ch.server_id is null then exists(select 1 from public.friendships f where f.accepted
      and least(f.requester,f.addressee)=ch.dm_a and greatest(f.requester,f.addressee)=ch.dm_b)
    else not public.is_muted(ch.server_id)
      and ((not ch.readonly and ch.kind<>'anuncios') or public.has_perm(ch.server_id,'messages')) end) $$;
create or replace function public.can_call(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c
    and case when ch.server_id is null then public.can_write(c) else not public.is_muted(ch.server_id) end) $$;

create or replace function public.on_message() returns trigger language plpgsql security definer set search_path='' as $$
declare espera int; srv uuid;
begin
  if tg_op='UPDATE' then
    if new.content is distinct from old.content then
      new.edited_at := case when old.content like '📞 %' and new.content like '📞 %' then old.edited_at else now() end;
    else new.edited_at := old.edited_at; end if;
    return new;
  end if;
  if (select count(*) from public.messages where user_id=new.user_id and created_at>now()-interval '10 seconds')>=25 then
    raise exception 'Vas demasiado rápido. Espera unos segundos';
  end if;
  select slowmode,server_id into espera,srv from public.channels where id=new.channel_id;
  if espera>0 and not public.has_perm(srv,'messages') and exists(select 1 from public.messages
    where user_id=new.user_id and channel_id=new.channel_id and created_at>now()-make_interval(secs=>espera)) then
    raise exception 'Modo lento: espera % s entre mensajes',espera;
  end if;
  return new;
end $$;

-- Registro de moderación
create table if not exists public.audit(
  id bigint generated always as identity primary key,
  server_id uuid not null references public.servers on delete cascade,
  actor uuid references public.profiles on delete set null,
  action text not null, target text not null default '', at timestamptz not null default now()
);
create index if not exists audit_servidor on public.audit(server_id,id desc);
alter table public.audit enable row level security;
revoke all on public.audit from anon, authenticated;
grant select on public.audit to authenticated;
drop policy if exists au1 on public.audit;
create policy au1 on public.audit for select to authenticated using (public.has_perm(server_id,'server'));
create or replace function public.note(s uuid,a text,t text) returns void language sql security definer set search_path='' as $$
  insert into public.audit(server_id,actor,action,target)
  select s,(select id from public.profiles where id=auth.uid()),a,coalesce(t,'') where exists(select 1 from public.servers where id=s) $$;
revoke execute on function public.note(uuid,text,text) from public, anon, authenticated;
create or replace function public.on_audit() returns trigger language plpgsql security definer set search_path='' as $$
declare r jsonb := to_jsonb(case when tg_op='DELETE' then old else new end);
begin
  if tg_table_name='members' then
    if (r->>'user_id')::uuid is distinct from auth.uid()
      and not exists(select 1 from public.bans where server_id=(r->>'server_id')::uuid and user_id=(r->>'user_id')::uuid)
    then perform public.note((r->>'server_id')::uuid,'expulsar',(select username from public.profiles where id=(r->>'user_id')::uuid)); end if;
  elsif r->>'server_id' is not null then
    perform public.note((r->>'server_id')::uuid,
      case tg_op when 'INSERT' then 'crear ' when 'DELETE' then 'borrar ' else 'editar ' end||case tg_table_name when 'roles' then 'rango' else 'canal' end,r->>'name');
  end if;
  return null;
end $$;
drop trigger if exists on_audit on public.channels;
create trigger on_audit after insert or update or delete on public.channels for each row execute function public.on_audit();
drop trigger if exists on_audit on public.roles;
create trigger on_audit after insert or update or delete on public.roles for each row execute function public.on_audit();
drop trigger if exists on_audit on public.members;
create trigger on_audit after delete on public.members for each row execute function public.on_audit();

create or replace function public.mute_member(s uuid,u uuid,minutes int) returns void language plpgsql security definer set search_path='' as $$
begin
  if not coalesce(public.has_perm(s,'mute') and public.top_role(s,u)<public.top_role(s,auth.uid()),false)
    then raise exception 'No tienes permiso'; end if;
  update public.members set muted_until=case when minutes>0 then now()+make_interval(mins=>least(minutes,40320)) end where server_id=s and user_id=u;
  perform public.note(s,case when minutes>0 then 'silenciar '||least(minutes,40320)||' min' else 'quitar silencio' end,(select username from public.profiles where id=u));
end $$;
create or replace function public.ban_member(s uuid,u uuid) returns void language plpgsql security definer set search_path='' as $$
begin
  if not coalesce(public.has_perm(s,'ban') and public.top_role(s,u)<public.top_role(s,auth.uid()),false)
    then raise exception 'No tienes permiso'; end if;
  insert into public.bans values(s,u) on conflict do nothing;
  delete from public.members where server_id=s and user_id=u;
  perform public.note(s,'banear',(select username from public.profiles where id=u));
end $$;

-- Invitaciones con enlace
create table if not exists public.invites(
  code text primary key default substr(replace(gen_random_uuid()::text,'-',''),1,12),
  server_id uuid not null references public.servers on delete cascade,
  creator uuid not null references public.profiles on delete cascade,
  expires_at timestamptz, max_uses int check (max_uses between 1 and 1000), uses int not null default 0
);
create index if not exists invites_servidor on public.invites(server_id);
alter table public.invites enable row level security;
revoke all on public.invites from anon, authenticated;
grant select,delete on public.invites to authenticated;
drop policy if exists in1 on public.invites;
create policy in1 on public.invites for select to authenticated using (creator=auth.uid() or public.has_perm(server_id,'server'));
drop policy if exists in2 on public.invites;
create policy in2 on public.invites for delete to authenticated using (creator=auth.uid() or public.has_perm(server_id,'server'));
create or replace function public.create_invite(s uuid,hours int default 168,uses int default null) returns text language plpgsql security definer set search_path='' as $$
declare c text;
begin
  if not coalesce(public.is_member(s) and (public.has_perm(s,'invite') or public.has_perm(s,'server')
    or (select invites_open from public.servers where id=s)),false) then raise exception 'No tienes permiso'; end if;
  insert into public.invites(server_id,creator,expires_at,max_uses)
    values(s,auth.uid(),case when hours>0 then now()+make_interval(hours=>least(hours,8760)) end,create_invite.uses) returning invites.code into c;
  return c;
end $$;
create or replace function public.invite_info(c text) returns table(name text,description text,icon_path text,members bigint) language sql security definer stable set search_path='' as $$
  select s.name,s.description,s.icon_path,(select count(*) from public.members m where m.server_id=s.id) from public.servers s
  where s.invite=c or s.id=(select i.server_id from public.invites i where i.code=c
    and (i.expires_at is null or i.expires_at>now()) and (i.max_uses is null or i.uses<i.max_uses)) $$;
grant execute on function public.invite_info(text) to anon, authenticated;
create or replace function public.join_server(code text) returns uuid language plpgsql security definer set search_path='' as $$
declare s uuid; temporal boolean := false;
begin
  if auth.uid() is null then raise exception 'sin sesión'; end if;
  select id into s from public.servers where invite=join_server.code;
  if s is null then
    select i.server_id into s from public.invites i where i.code=join_server.code
      and (i.expires_at is null or i.expires_at>now()) and (i.max_uses is null or i.uses<i.max_uses) for update;
    temporal := true;
  end if;
  if s is null then raise exception 'Esta invitación no es válida o ha caducado'; end if;
  if exists(select 1 from public.bans where server_id=s and user_id=auth.uid()) then raise exception 'Estás baneado de este servidor'; end if;
  insert into public.members(server_id,user_id) values(s,auth.uid()) on conflict do nothing;
  if found and temporal then update public.invites i set uses=i.uses+1 where i.code=join_server.code; end if;
  return s;
end $$;

-- Bot: ajustes de cada servidor y avisos
create table if not exists public.bot_settings(
  server_id uuid primary key references public.servers on delete cascade,
  moderate boolean not null default true, answer boolean not null default true,
  rules text not null default '' check (char_length(rules)<=3000)
);
insert into public.bot_settings(server_id) select id from public.servers on conflict do nothing;
create or replace function public.on_server() returns trigger language plpgsql security definer set search_path='' as $$
begin insert into public.bot_settings(server_id) values(new.id) on conflict do nothing; return null; end $$;
drop trigger if exists on_server on public.servers;
create trigger on_server after insert on public.servers for each row execute function public.on_server();
alter table public.bot_settings enable row level security;
revoke all on public.bot_settings from anon, authenticated;
grant select, update(moderate,answer,rules) on public.bot_settings to authenticated;
drop policy if exists bo1 on public.bot_settings;
create policy bo1 on public.bot_settings for select to authenticated using (public.is_member(server_id));
drop policy if exists bo2 on public.bot_settings;
create policy bo2 on public.bot_settings for update to authenticated using (public.has_perm(server_id,'server')) with check (public.has_perm(server_id,'server'));
create table if not exists public.warnings(
  id bigint generated always as identity primary key,
  server_id uuid not null references public.servers on delete cascade,
  user_id uuid not null references public.profiles on delete cascade,
  reason text not null, at timestamptz not null default now()
);
create index if not exists warnings_miembro on public.warnings(server_id,user_id,at);
alter table public.warnings enable row level security;
revoke all on public.warnings from anon, authenticated;
grant select,delete on public.warnings to authenticated;
drop policy if exists wa1 on public.warnings;
create policy wa1 on public.warnings for select to authenticated using (user_id=auth.uid() or public.has_perm(server_id,'mute'));
drop policy if exists wa2 on public.warnings;
create policy wa2 on public.warnings for delete to authenticated using (public.has_perm(server_id,'mute') and user_id<>auth.uid());

commit;
begin;

-- Bot: su cuenta (sin contraseña, nadie puede entrar en ella) y su clave propia
create table if not exists public.bot_config(
  id boolean primary key default true check (id), key text not null default replace(gen_random_uuid()::text||gen_random_uuid()::text,'-',''), url text
);
insert into public.bot_config default values on conflict do nothing;
alter table public.bot_config enable row level security;
revoke all on public.bot_config from anon, authenticated;
do $$ begin
  if not exists(select 1 from auth.users where id='b0700000-0000-4000-8000-000000000000') then
    insert into auth.users(id,raw_user_meta_data) values('b0700000-0000-4000-8000-000000000000','{"username":"bot_respawn"}');
    update public.profiles set display_name='Bot de Respawn',color='#00e5c3',bio='Modero y respondo dudas. Mencióname con @bot_respawn' where id='b0700000-0000-4000-8000-000000000000';
  end if;
end $$;
do $$ begin
  update auth.users set aud='authenticated',role='authenticated',confirmation_token='',recovery_token='',email_change='',email_change_token_new=''
    where id='b0700000-0000-4000-8000-000000000000';
exception when undefined_column then null; end $$;

create or replace function public.on_server() returns trigger language plpgsql security definer set search_path='' as $$
begin
  insert into public.bot_settings(server_id) values(new.id) on conflict do nothing;
  insert into public.members(server_id,user_id) values(new.id,'b0700000-0000-4000-8000-000000000000') on conflict do nothing;
  return null;
end $$;
alter table public.bot_config add column if not exists added boolean not null default false;
insert into public.members(server_id,user_id) select id,'b0700000-0000-4000-8000-000000000000' from public.servers
  where not (select added from public.bot_config) on conflict do nothing;
update public.bot_config set added=true;

create or replace function public.bot_ok(k text) returns void language plpgsql security definer set search_path='' as $$
begin if not exists(select 1 from public.bot_config where key=k) then raise exception 'No tienes permiso'; end if; end $$;
create or replace function public.is_staff(s uuid,u uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.servers where id=s and owner=u) or exists(select 1 from public.member_roles m
    join public.roles r on r.id=m.role_id where m.server_id=s and m.user_id=u and (r.p_admin or r.p_messages)) $$;

create or replace function public.bot_context(k text,m bigint) returns jsonb language plpgsql security definer set search_path='' as $$
declare x public.messages; ch public.channels; aj public.bot_settings; bot uuid := 'b0700000-0000-4000-8000-000000000000'; mo boolean; re boolean;
begin
  perform public.bot_ok(k);
  select * into x from public.messages where id=m; if not found or x.user_id=bot or x.content='' then return null; end if;
  select * into ch from public.channels where id=x.channel_id and server_id is not null; if not found then return null; end if;
  if not exists(select 1 from public.members where server_id=ch.server_id and user_id=bot) then return null; end if;
  select * into aj from public.bot_settings where server_id=ch.server_id;
  mo := aj.moderate and not public.is_staff(ch.server_id,x.user_id) and not (select is_bot from public.profiles where id=x.user_id);
  re := aj.answer and x.edited_at is null and x.content ~* '(^|[^a-z0-9_])@bot_respawn($|[^a-z0-9_])'
    and (select count(*) from public.messages where user_id=bot and channel_id=ch.id and created_at>now()-interval '1 minute')<8;
  if not mo and not re then return null; end if;
  return jsonb_build_object('canal',ch.id,'servidor',(select name from public.servers where id=ch.server_id),
    'autor',(select coalesce(nullif(display_name,''),username) from public.profiles where id=x.user_id),'texto',x.content,'moderar',mo,'responder',re,'normas',aj.rules,
    'recientes',(select count(*) from public.messages y join public.channels c on c.id=y.channel_id where c.server_id=ch.server_id and y.user_id=x.user_id and y.id<=x.id and y.created_at>x.created_at-interval '6 seconds'),
    'iguales',(select count(*) from public.messages y join public.channels c on c.id=y.channel_id where c.server_id=ch.server_id and y.user_id=x.user_id and y.id<=x.id and y.content=x.content and y.created_at>x.created_at-interval '6 seconds'),
    'historial',case when re then coalesce((select jsonb_agg(jsonb_build_object('bot',h.user_id=bot,'autor',h.username,'texto',left(h.content,500)) order by h.id)
      from (select y.id,y.user_id,y.content,p.username from public.messages y join public.profiles p on p.id=y.user_id
        where y.channel_id=ch.id and y.id<x.id and y.content<>'' order by y.id desc limit 10) h),'[]') else '[]'::jsonb end);
end $$;
create or replace function public.bot_say(k text,c uuid,t text) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.bot_ok(k);
  insert into public.messages(channel_id,user_id,content) select id,'b0700000-0000-4000-8000-000000000000',left(t,2000) from public.channels where id=c and server_id is not null;
end $$;
create or replace function public.bot_punish(k text,m bigint,reason text) returns void language plpgsql security definer set search_path='' as $$
declare u uuid; c uuid; s uuid; n int; q text; hecho text;
begin
  perform public.bot_ok(k);
  select x.user_id,x.channel_id,ch.server_id into u,c,s from public.messages x join public.channels ch on ch.id=x.channel_id where x.id=m;
  if s is null or public.is_staff(s,u) then return; end if;
  select username into q from public.profiles where id=u;
  delete from public.messages where id=m;
  if not exists(select 1 from public.members where server_id=s and user_id=u) then return; end if;
  insert into public.warnings(server_id,user_id,reason) values(s,u,left(bot_punish.reason,200));
  select count(*) into n from public.warnings w where w.server_id=s and w.user_id=u and w.at>now()-interval '30 days';
  if n>=4 then
    insert into public.bans values(s,u) on conflict do nothing; delete from public.members where server_id=s and user_id=u; hecho := 'baneado';
  elsif n>=2 then
    update public.members set muted_until=greatest(muted_until,now()+case n when 2 then interval '10 minutes' else interval '1 hour' end) where server_id=s and user_id=u;
    hecho := case n when 2 then 'silenciado 10 minutos' else 'silenciado 1 hora' end;
  else hecho := 'avisado'; end if;
  perform public.note(s,'bot: '||hecho||' ('||left(bot_punish.reason,100)||')',q);
  perform public.bot_say(k,c,'⚠️ @'||q||', mensaje borrao. Motivo: '||left(bot_punish.reason,100)||'. Aviso '||least(n,4)||'/4: '||hecho||'.');
end $$;

create or replace function public.on_message() returns trigger language plpgsql security definer set search_path='' as $$
declare espera int; srv uuid;
begin
  if tg_op='UPDATE' then
    if new.content is distinct from old.content then
      new.edited_at := case when old.content like '📞 %' and new.content like '📞 %' then old.edited_at else now() end;
    else new.edited_at := old.edited_at; end if;
    return new;
  end if;
  if new.user_id='b0700000-0000-4000-8000-000000000000' then return new; end if;
  if (select count(*) from public.messages where user_id=new.user_id and created_at>now()-interval '10 seconds')>=25 then
    raise exception 'Vas demasiado rápido. Espera unos segundos';
  end if;
  select slowmode,server_id into espera,srv from public.channels where id=new.channel_id;
  if espera>0 and not public.has_perm(srv,'messages') and exists(select 1 from public.messages
    where user_id=new.user_id and channel_id=new.channel_id and created_at>now()-make_interval(secs=>espera)) then
    raise exception 'Modo lento: espera % s entre mensajes',espera;
  end if;
  return new;
end $$;

-- Bots de los usuarios: cada servidor puede tener los suyos, con órdenes, IA y un token para programarlos
alter table public.profiles add column if not exists is_bot boolean not null default false;
update public.profiles set is_bot=true where id='b0700000-0000-4000-8000-000000000000' and not is_bot;
create table if not exists public.bots(
  id uuid primary key references public.profiles on delete cascade,
  server_id uuid not null references public.servers on delete cascade,
  ai boolean not null default false, persona text not null default '' check (char_length(persona)<=1500),
  commands text not null default '' check (char_length(commands)<=6000),
  token_hash text unique, created_at timestamptz not null default now()
);
create index if not exists bots_servidor on public.bots(server_id);
alter table public.bots enable row level security;
revoke all on public.bots from anon, authenticated;
grant select(id,server_id,ai,persona,commands,created_at) on public.bots to authenticated;
drop policy if exists bt1 on public.bots;
create policy bt1 on public.bots for select to authenticated using (public.has_perm(server_id,'server'));
create or replace function public.on_bot_deleted() returns trigger language plpgsql security definer set search_path='' as $$
begin delete from auth.users where id=old.id; return null; end $$;
drop trigger if exists on_bot_deleted on public.bots;
create trigger on_bot_deleted after delete on public.bots for each row execute function public.on_bot_deleted();

create or replace function public.bot_mine(b uuid) returns uuid language plpgsql security definer stable set search_path='' as $$
declare s uuid;
begin
  select server_id into s from public.bots where id=b;
  if s is null or not coalesce(public.has_perm(s,'server'),false) then raise exception 'No tienes permiso'; end if;
  return s;
end $$;
create or replace function public.bot_token(b uuid) returns text language plpgsql security definer set search_path='' as $$
declare t text := 'rb_'||replace(gen_random_uuid()::text||gen_random_uuid()::text,'-','');
begin
  perform public.bot_mine(b);
  update public.bots set token_hash=encode(sha256(convert_to(t,'UTF8')),'hex') where id=b;
  return t;
end $$;
create or replace function public.create_bot(s uuid,username text) returns uuid language plpgsql security definer set search_path='' as $$
declare b uuid := gen_random_uuid(); n text := lower(trim(both '@ ' from create_bot.username));
begin
  if not coalesce(public.has_perm(s,'server'),false) then raise exception 'No tienes permiso'; end if;
  perform 1 from public.servers where id=s for update;
  if (select count(*) from public.bots where server_id=s)>=5 then raise exception 'Cada servidor puede tener 5 bots como mucho'; end if;
  if n !~ '^[a-z0-9_]{3,20}$' then raise exception 'El nombre del bot lleva de 3 a 20 letras sin tildes, números o _'; end if;
  if exists(select 1 from public.profiles p where p.username=n) then raise exception 'Ese nombre ya está cogido'; end if;
  insert into auth.users(id,raw_user_meta_data) values(b,jsonb_build_object('username',n));
  begin
    update auth.users set aud='authenticated',role='authenticated',confirmation_token='',recovery_token='',email_change='',email_change_token_new='' where id=b;
  exception when undefined_column then null; end;
  update public.profiles set is_bot=true,color='#00e5c3',bio='Bot de '||(select name from public.servers where id=s) where id=b;
  insert into public.bots(id,server_id) values(b,s);
  insert into public.members(server_id,user_id) values(s,b);
  perform public.note(s,'crear bot',n);
  return b;
end $$;
create or replace function public.edit_bot(b uuid,name text,ai boolean,persona text,commands text) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.bot_mine(b);
  update public.profiles set display_name=left(trim(edit_bot.name),32) where id=b;
  update public.bots set ai=edit_bot.ai,persona=edit_bot.persona,commands=edit_bot.commands where id=b;
end $$;
create or replace function public.delete_bot(b uuid) returns void language plpgsql security definer set search_path='' as $$
declare s uuid := public.bot_mine(b); n text;
begin
  select username into n from public.profiles where id=b;
  delete from public.bots where id=b;
  perform public.note(s,'borrar bot',n);
end $$;

create or replace function public.bot_sees(b uuid,c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.channels ch join public.members me on me.server_id=ch.server_id and me.user_id=b
    where ch.id=c and (not ch.private or exists(select 1 from public.channel_roles cr join public.member_roles m on m.role_id=cr.role_id
      where cr.channel_id=c and m.user_id=b))) $$;
create or replace function public.bot_free(b uuid,c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select (select count(*) from public.messages where user_id=b and channel_id=c and created_at>now()-interval '1 minute')<8 $$;
revoke execute on function public.bot_mine(uuid), public.bot_sees(uuid,uuid), public.bot_free(uuid,uuid) from public, anon, authenticated;

-- Nadie puede usar el nombre de otro, ni como usuario ni como nombre visible. Los que ya estén repetidos se quedan hasta que los cambien
create or replace function public.name_key(t text) returns text language sql immutable set search_path='' as $$
  select lower(regexp_replace(normalize(coalesce(t,''),NFKC),'[[:space:]\u00ad\u200b-\u200f\u2028-\u202f\u2060-\u206f\u3164\ufeff]+','','g')) $$;
create index if not exists profiles_visible on public.profiles(public.name_key(display_name));
create index if not exists profiles_usuario on public.profiles(public.name_key(username));
create or replace function public.on_name() returns trigger language plpgsql security definer set search_path='' as $$
declare k text := public.name_key(coalesce(nullif(new.display_name,''),new.username));
begin
  if tg_op='UPDATE' and new.display_name is not distinct from old.display_name then return new; end if;
  if k='' then new.display_name := ''; k := public.name_key(new.username); end if;
  perform pg_advisory_xact_lock(hashtextextended(k,7));
  if exists(select 1 from public.profiles p where p.id<>new.id and (public.name_key(p.username)=k or public.name_key(p.display_name)=k)) then
    raise exception 'Ese nombre ya está en uso'; end if;
  return new;
end $$;
drop trigger if exists on_name on public.profiles;
create trigger on_name before insert or update of display_name on public.profiles for each row execute function public.on_name();

-- Órdenes: una por línea, «!orden = respuesta». {usuario} es quien la escribe
create or replace function public.bot_commands() returns trigger language plpgsql security definer set search_path='' as $$
declare r record; l text; dice text;
begin
  if new.content !~ '^[!/.?$][^[:space:]=]' or (select is_bot from public.profiles where id=new.user_id) then return null; end if;
  for r in select b.id,b.commands from public.bots b join public.channels ch on ch.server_id=b.server_id where ch.id=new.channel_id and b.commands<>'' loop
    foreach l in array string_to_array(r.commands,chr(10)) loop
      dice := trim(substr(l,strpos(l,'=')+1));
      if strpos(l,'=')>1 and dice<>'' and lower(trim(split_part(l,'=',1)))=lower(split_part(new.content,' ',1)) then
        if public.bot_sees(r.id,new.channel_id) and public.bot_free(r.id,new.channel_id) then
          insert into public.messages(channel_id,user_id,content)
            values(new.channel_id,r.id,left(replace(dice,'{usuario}','@'||(select username from public.profiles where id=new.user_id)),2000));
        end if;
        exit;
      end if;
    end loop;
  end loop;
  return null;
exception when others then return null;
end $$;
drop trigger if exists bot_commands on public.messages;
create trigger bot_commands after insert on public.messages for each row execute function public.bot_commands();

-- IA de los bots de usuarios: a cuáles se menciona en el mensaje. Como mucho 60 respuestas al día por bot, para no gastar el cupo de todos
create or replace function public.bots_context(k text,m bigint) returns jsonb language plpgsql security definer set search_path='' as $$
declare x public.messages; ch public.channels;
begin
  perform public.bot_ok(k);
  select * into x from public.messages where id=m; if not found or x.content='' or x.edited_at is not null then return '[]'; end if;
  if (select is_bot from public.profiles where id=x.user_id) then return '[]'; end if;
  select * into ch from public.channels where id=x.channel_id and server_id is not null; if not found then return '[]'; end if;
  return coalesce((select jsonb_agg(jsonb_build_object('bot',b.id,'nombre',coalesce(nullif(p.display_name,''),p.username),'persona',b.persona,'canal',ch.id,
      'servidor',(select name from public.servers where id=ch.server_id),'autor',(select username from public.profiles where id=x.user_id),'texto',x.content,
      'historial',coalesce((select jsonb_agg(jsonb_build_object('bot',h.user_id=b.id,'autor',h.username,'texto',left(h.content,500)) order by h.id)
        from (select y.id,y.user_id,y.content,q.username from public.messages y join public.profiles q on q.id=y.user_id
          where y.channel_id=ch.id and y.id<x.id and y.content<>'' order by y.id desc limit 10) h),'[]')))
    from public.bots b join public.profiles p on p.id=b.id
    where b.server_id=ch.server_id and b.ai and x.content ~* ('(^|[^a-z0-9_])@'||p.username||'($|[^a-z0-9_])')
      and public.bot_sees(b.id,ch.id) and public.bot_free(b.id,ch.id)
      and (select count(*) from public.messages y where y.user_id=b.id and y.created_at>now()-interval '1 day')<60),'[]');
end $$;
create or replace function public.bot_say_as(k text,b uuid,c uuid,t text) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.bot_ok(k);
  if not public.bot_sees(b,c) then return; end if;
  insert into public.messages(channel_id,user_id,content) values(c,b,left(t,2000));
end $$;

-- Para programar un bot desde fuera, con su token
create or replace function public.bot_login(token text) returns uuid language plpgsql security definer stable set search_path='' as $$
declare b uuid;
begin
  select id into b from public.bots where token_hash=encode(sha256(convert_to(token,'UTF8')),'hex');
  if b is null then raise exception 'Token no válido'; end if;
  return b;
end $$;
revoke execute on function public.bot_login(text) from public, anon, authenticated;
create or replace function public.bot_info(token text) returns jsonb language plpgsql security definer stable set search_path='' as $$
declare b uuid := public.bot_login(token);
begin
  return (select jsonb_build_object('id',b,'username',(select username from public.profiles where id=b),'server',(select jsonb_build_object('id',s.id,'name',s.name) from public.servers s where s.id=x.server_id),
    'channels',coalesce((select jsonb_agg(jsonb_build_object('id',c.id,'name',c.name) order by c.position) from public.channels c where c.server_id=x.server_id and public.bot_sees(b,c.id)),'[]'))
    from public.bots x where x.id=b);
end $$;
create or replace function public.bot_read(token text,channel uuid,after bigint default 0) returns jsonb language plpgsql security definer stable set search_path='' as $$
declare b uuid := public.bot_login(token);
begin
  if not public.bot_sees(b,channel) then raise exception 'El bot no ve ese canal'; end if;
  return coalesce((select jsonb_agg(to_jsonb(h) order by h.id) from (select y.id,p.username as author,p.is_bot as bot,y.content,y.created_at from public.messages y join public.profiles p on p.id=y.user_id
    where y.channel_id=channel and y.id>after order by y.id desc limit 50) h),'[]');
end $$;
create or replace function public.bot_send(token text,channel uuid,content text) returns bigint language plpgsql security definer set search_path='' as $$
declare b uuid := public.bot_login(token); i bigint;
begin
  if not public.bot_sees(b,channel) then raise exception 'El bot no ve ese canal'; end if;
  if trim(coalesce(bot_send.content,''))='' then raise exception 'El mensaje está vacío'; end if;
  if (select count(*) from public.messages y where y.user_id=b and y.created_at>now()-interval '1 minute')>=30 then raise exception 'Como mucho 30 mensajes por minuto'; end if;
  insert into public.messages(channel_id,user_id,content) values(channel,b,left(bot_send.content,2000)) returning id into i;
  return i;
end $$;
grant execute on function public.bot_info(text), public.bot_read(text,uuid,bigint), public.bot_send(text,uuid,text) to anon, authenticated;

-- Avisa al bot de cada mensaje. Si algo falla, el mensaje se envía igual
create or replace function public.call_bot() returns trigger language plpgsql security definer set search_path='' as $$
declare cfg public.bot_config;
begin
  if (select is_bot from public.profiles where id=new.user_id) then return null; end if;
  select * into cfg from public.bot_config where url is not null; if not found then return null; end if;
  if not exists(select 1 from public.channels ch join public.members me on me.server_id=ch.server_id
    where ch.id=new.channel_id and me.user_id='b0700000-0000-4000-8000-000000000000')
    and not exists(select 1 from public.channels ch join public.bots b on b.server_id=ch.server_id where ch.id=new.channel_id and b.ai) then return null; end if;
  perform net.http_post(url:=cfg.url,body:=jsonb_build_object('id',new.id),headers:=jsonb_build_object('Content-Type','application/json','x-bot-key',cfg.key));
  return null;
exception when others then return null;
end $$;
drop trigger if exists call_bot on public.messages;
create trigger call_bot after insert or update of content on public.messages for each row execute function public.call_bot();

commit;
do $$ begin create extension if not exists pg_net; exception when others then raise notice 'Activa pg_net en Database > Extensions'; end $$;
select 'Respawn está al día' as resultado;
