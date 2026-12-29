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
do $$ begin
  alter table public.reactions drop constraint if exists reactions_emoji_check;
  alter table public.reactions add constraint reactions_emoji_check check (char_length(emoji) between 1 and 12 and (emoji !~ '[[:alnum:][:space:]<>&"]' or emoji ~ ('^[0-9#*]' || chr(65039) || '?' || chr(8419) || '$')));
end $$;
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
-- Canal «yo:<cuenta>»: solo lo oyen y hablan los aparatos de esa misma cuenta.
drop policy if exists respawn_aparatos_oir on realtime.messages;
drop policy if exists respawn_aparatos_hablar on realtime.messages;
create policy respawn_aparatos_oir on realtime.messages for select to authenticated using (
  extension in ('broadcast','presence') and realtime.topic()='yo:'||(select auth.uid())::text);
create policy respawn_aparatos_hablar on realtime.messages for insert to authenticated with check (
  extension in ('broadcast','presence') and realtime.topic()='yo:'||(select auth.uid())::text);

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
    update public.profiles set display_name='RespawnIA',color='#00e5c3',bio='Modero y respondo dudas. Mencióname con @bot_respawn' where id='b0700000-0000-4000-8000-000000000000';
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
  if k in ('todos','everyone') or (tg_op='INSERT' and new.username in ('todos','everyone')) then raise exception 'Ese nombre está reservado'; end if;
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
begin;

-- ============================================================
-- Comandos con / de RespawnIA
-- ============================================================
-- card: quién lo pidió, con qué comando y qué botones lleva. Solo lo pone el bot
alter table public.messages add column if not exists card jsonb;
alter table public.channels add column if not exists tts boolean not null default false;
alter table public.bot_settings add column if not exists levels boolean not null default true, add column if not exists welcome boolean not null default true;
grant update(levels,welcome) on public.bot_settings to authenticated;

create table if not exists public.channel_members(
  channel_id uuid references public.channels on delete cascade, user_id uuid references public.profiles on delete cascade, primary key(channel_id,user_id));
create table if not exists public.bot_cards(
  message_id bigint primary key references public.messages on delete cascade, kind text not null, data jsonb not null default '{}', ends timestamptz);
create index if not exists bot_cards_fin on public.bot_cards(ends) where ends is not null;
create table if not exists public.reminders(
  id bigint generated always as identity primary key, user_id uuid not null references public.profiles on delete cascade,
  channel_id uuid not null references public.channels on delete cascade, content text not null, at timestamptz not null);
create index if not exists reminders_fecha on public.reminders(at);
create table if not exists public.birthdays(
  server_id uuid references public.servers on delete cascade, user_id uuid references public.profiles on delete cascade,
  day int not null, month int not null, done int not null default 0, primary key(server_id,user_id));
create table if not exists public.levels(
  server_id uuid references public.servers on delete cascade, user_id uuid references public.profiles on delete cascade,
  xp int not null default 0, last timestamptz not null default now(), primary key(server_id,user_id));
create table if not exists public.level_roles(
  server_id uuid references public.servers on delete cascade, level int, role_id uuid not null references public.roles on delete cascade, primary key(server_id,level));
create table if not exists public.bot_jobs(
  id bigint generated always as identity primary key, channel_id uuid not null references public.channels on delete cascade,
  user_id uuid not null references public.profiles on delete cascade, kind text not null, data jsonb not null, at timestamptz not null default now(), done boolean not null default false);
create table if not exists public.bot_uses(user_id uuid primary key references public.profiles on delete cascade, since timestamptz not null default now(), n int not null default 0);
do $$ declare t text; begin
  foreach t in array array['channel_members','bot_cards','reminders','birthdays','levels','level_roles','bot_jobs','bot_uses'] loop
    execute format('alter table public.%I enable row level security',t);
    execute format('revoke all on public.%I from anon, authenticated',t);
  end loop;
end $$;

create or replace function public.see_channel(s uuid,c uuid,priv boolean) returns boolean language sql security definer stable set search_path='' as $$
  select public.is_member(s) and (not priv or public.has_perm(s,'channels') or exists(
    select 1 from public.channel_roles cr join public.member_roles m on m.role_id=cr.role_id
    where cr.channel_id=c and m.user_id=auth.uid())
    or exists(select 1 from public.channel_members cm where cm.channel_id=c and cm.user_id=auth.uid())) $$;

create or replace function public.bot() returns uuid language sql immutable set search_path='' as $$ select 'b0700000-0000-4000-8000-000000000000'::uuid $$;
create or replace function public.bot_name(u uuid) returns text language sql security definer stable set search_path='' as $$
  select coalesce((select coalesce(nullif(display_name,''),username) from public.profiles where id=u),'alguien') $$;
create or replace function public.bot_at(u uuid) returns text language sql security definer stable set search_path='' as $$
  select '@'||coalesce((select username from public.profiles where id=u),'alguien') $$;
create or replace function public.bot_day(d timestamptz,h boolean default false) returns text language sql stable set search_path='' as $$
  select to_char(d at time zone 'Europe/Madrid',case when h then 'DD/MM HH24:MI' else 'DD/MM/YYYY' end) $$;
create or replace function public.bot_post(c uuid,t text,card jsonb default null) returns bigint language sql security definer set search_path='' as $$
  insert into public.messages(channel_id,user_id,content,card) values(c,public.bot(),left(t,2000),card) returning id $$;
create or replace function public.bot_place(s uuid,k text) returns uuid language sql security definer stable set search_path='' as $$
  select id from public.channels where server_id=s and lower(name) ~ k order by position limit 1 $$;
create or replace function public.bot_time(t text) returns interval language plpgsql immutable set search_path='' as $$
declare r text[]; i interval := '0'; hay boolean := false;
begin
  if t ~ '^\s*\d{1,6}\s*$' then return make_interval(mins=>trim(t)::int); end if;
  for r in select regexp_matches(lower(t),'(\d{1,6})\s*(d|h|m|s)','g') loop
    hay := true; i := i+(r[1]||case r[2] when 'd' then ' days' when 'h' then ' hours' when 'm' then ' minutes' else ' seconds' end)::interval;
  end loop;
  return case when hay then i end;
end $$;
create or replace function public.bot_level(xp int,out n int,out lleva int,out pide int) language plpgsql immutable set search_path='' as $$
begin
  n := 0; lleva := xp;
  loop pide := 5*n*n+50*n+100; exit when lleva<pide; lleva := lleva-pide; n := n+1; end loop;
end $$;
create or replace function public.bot_bar(a numeric,b numeric,largo int) returns text language sql immutable set search_path='' as $$
  select repeat('🟩',x)||repeat('⬛',largo-x) from (select case when b>0 then round(a/b*largo)::int else 0 end x) y $$;

-- Lista de comandos. p: permiso; s: solo lo ve quien lo usa; o: opciones (t: tipo, r: obligatoria)
create or replace function public.bot_specs() returns jsonb language sql immutable set search_path='' as $$ select '[
{"n":"ayuda","d":"Qué puede hacer el bot","s":1},
{"n":"normas","d":"Ver las normas del servidor","s":1},
{"n":"nivel","d":"Ver tu nivel o el de otro usuario","o":[{"n":"usuario","d":"De quién","t":"usuario"}]},
{"n":"top","d":"Ranking de niveles del servidor"},
{"n":"cumple","d":"Guardar tu cumpleaños","s":1,"o":[{"n":"fecha","d":"Día/mes, ej.: 15/03","t":"palabra","r":1}]},
{"n":"cumples","d":"Próximos cumpleaños del servidor"},
{"n":"recordar","d":"Te recuerdo algo más tarde","s":1,"o":[{"n":"cuando","d":"Ej.: 10m, 2h, 1d","t":"palabra","r":1},{"n":"que","d":"Qué te recuerdo","t":"texto","r":1,"ma":500}]},
{"n":"encuesta","d":"Crear una encuesta con botones","o":[{"n":"pregunta","d":"La pregunta","t":"texto","r":1,"ma":300},{"n":"opciones","d":"Separadas por |, ej.: Pizza | Tortilla","t":"texto","ma":1000},{"n":"horas","d":"Cuánto dura: 1-168, por defecto 24","t":"numero","mi":1,"ma":168},{"n":"multiple","d":"¿Se puede votar más de una?","t":"opcion","v":["sí","no"]}]},
{"n":"userinfo","d":"Información de un usuario","o":[{"n":"usuario","d":"De quién","t":"usuario"}]},
{"n":"serverinfo","d":"Información del servidor"},
{"n":"resumen","d":"Resumen con IA de lo último que se ha hablado","o":[{"n":"mensajes","d":"Cuántos: 10-100, por defecto 50","t":"numero","mi":10,"ma":100}]},
{"n":"traducir","d":"Traducir un texto con IA","o":[{"n":"texto","d":"Texto a traducir","t":"texto","r":1,"ma":1500},{"n":"idioma","d":"A qué idioma, por defecto español","t":"texto","ma":40}]},
{"n":"8ball","d":"Pregúntale algo a la bola mágica","o":[{"n":"pregunta","d":"Tu pregunta","t":"texto","r":1,"ma":300}]},
{"n":"dado","d":"Tirar un dado","o":[{"n":"caras","d":"Número de caras, por defecto 6","t":"numero","mi":2,"ma":1000}]},
{"n":"moneda","d":"Cara o cruz"},
{"n":"ppt","d":"Piedra, papel o tijera contra el bot","o":[{"n":"eleccion","d":"Tu jugada","t":"opcion","r":1,"v":["piedra","papel","tijera"]}]},
{"n":"trivial","d":"Pregunta de trivial: el primero que acierte gana","o":[{"n":"tema","d":"Tema: historia, deportes, anime…","t":"texto","ma":100}]},
{"n":"tts","d":"Leer en voz alta el chat a quien esté en la llamada","o":[{"n":"accion","d":"Qué hago","t":"opcion","r":1,"v":["entrar","salir","saltar"]}]},
{"n":"warn","d":"Dar un aviso (con castigo por escalones)","p":"mute","o":[{"n":"usuario","d":"A quién","t":"usuario","r":1},{"n":"motivo","d":"Por qué","t":"texto","ma":200}]},
{"n":"warns","d":"Ver los avisos de un usuario","p":"mute","s":1,"o":[{"n":"usuario","d":"De quién","t":"usuario","r":1}]},
{"n":"quitarwarns","d":"Borrar todos los avisos de un usuario","p":"mute","s":1,"o":[{"n":"usuario","d":"De quién","t":"usuario","r":1}]},
{"n":"mute","d":"Silenciar a un usuario","p":"mute","o":[{"n":"usuario","d":"A quién","t":"usuario","r":1},{"n":"minutos","d":"Por defecto 10","t":"numero","mi":1,"ma":40320},{"n":"motivo","d":"Por qué","t":"texto","ma":200}]},
{"n":"unmute","d":"Quitar el silencio a un usuario","p":"mute","o":[{"n":"usuario","d":"A quién","t":"usuario","r":1}]},
{"n":"kick","d":"Expulsar a un usuario","p":"kick","o":[{"n":"usuario","d":"A quién","t":"usuario","r":1},{"n":"motivo","d":"Por qué","t":"texto","ma":200}]},
{"n":"ban","d":"Banear a un usuario y borrar sus mensajes de la última hora","p":"ban","o":[{"n":"usuario","d":"A quién","t":"usuario","r":1},{"n":"motivo","d":"Por qué","t":"texto","ma":200}]},
{"n":"unban","d":"Quitar el ban a un usuario","p":"ban","s":1,"o":[{"n":"id","d":"Su nombre de usuario o su id","t":"palabra","r":1}]},
{"n":"clear","d":"Borrar los últimos mensajes del canal","p":"messages","s":1,"o":[{"n":"cantidad","d":"Cuántos: 1-100","t":"numero","r":1,"mi":1,"ma":100}]},
{"n":"sorteo","d":"Crear un sorteo","p":"messages","o":[{"n":"premio","d":"Qué se sortea","t":"texto","r":1,"ma":200},{"n":"duracion","d":"Ej.: 30m, 2h, 1d; por defecto 1h","t":"palabra"},{"n":"ganadores","d":"Cuántos: 1-20, por defecto 1","t":"numero","mi":1,"ma":20}]},
{"n":"panelroles","d":"Mensaje con botones para coger rangos","p":"roles","o":[{"n":"titulo","d":"Título del mensaje","t":"texto","r":1,"ma":200},{"n":"rol1","d":"Rango","t":"rango","r":1},{"n":"rol2","d":"Rango","t":"rango"},{"n":"rol3","d":"Rango","t":"rango"},{"n":"rol4","d":"Rango","t":"rango"},{"n":"rol5","d":"Rango","t":"rango"}]},
{"n":"panelverificacion","d":"Crear el botón de verificación","p":"server","o":[{"n":"rol","d":"Rango que se da al verificarse","t":"rango","r":1}]},
{"n":"panelticket","d":"Publicar el panel de tickets con categorías","p":"server"},
{"n":"rolnivel","d":"Dar un rango al llegar a un nivel","p":"roles","s":1,"o":[{"n":"nivel","d":"Nivel: 1-500","t":"numero","r":1,"mi":1,"ma":500},{"n":"rol","d":"Rango","t":"rango","r":1}]},
{"n":"quitarrolnivel","d":"Quitar el rango automático de un nivel","p":"roles","s":1,"o":[{"n":"nivel","d":"Nivel","t":"numero","r":1,"mi":1,"ma":500}]},
{"n":"probarbienvenida","d":"Ver cómo queda la bienvenida (contigo)","p":"server","s":1}
]'::jsonb $$;

-- Lo que puede usar quien pregunta en ese canal, con las órdenes / de los bots del servidor
create or replace function public.bot_menu(c uuid) returns jsonb language plpgsql security definer stable set search_path='' as $$
declare s uuid; l jsonb := '[]'; suyas jsonb;
begin
  select server_id into s from public.channels where id=c; if s is null or not coalesce(public.can_see(c),false) then return l; end if;
  select coalesce(jsonb_agg(jsonb_build_object('n',n,'d',left(d,100),'b',b) order by n),'[]') into suyas from (
    select distinct on (n) lower(substr(trim(split_part(x,'=',1)),2)) n,trim(substr(x,strpos(x,'=')+1)) d,public.bot_name(b.id) b
    from public.bots b,lateral unnest(string_to_array(b.commands,chr(10))) x where b.server_id=s and x ~ '^/[^[:space:]=]+\s*=\s*\S' and public.bot_sees(b.id,c)) q;
  if exists(select 1 from public.members where server_id=s and user_id=public.bot()) then
    select coalesce(jsonb_agg(x||jsonb_build_object('b','RespawnIA') order by i),'[]') into l from jsonb_array_elements(public.bot_specs()) with ordinality z(x,i)
      where (not x ? 'p' or public.has_perm(s,x->>'p')) and not exists(select 1 from jsonb_array_elements(suyas) y where y->>'n'=x->>'n');
  end if;
  return suyas||l;
end $$;

-- «nombre: valor», o los valores en orden. Los usuarios y rangos salen ya como id
create or replace function public.bot_args(s uuid,cmd jsonb,t text) returns jsonb language plpgsql security definer stable set search_path='' as $$
declare o jsonb := coalesce(cmd->'o','[]'); r jsonb := '{}'; x jsonb; k text; v text; tipo text; resto text; nombres text; trozos text[]; i int; bien boolean; id uuid; uso text;
begin
  select string_agg(e->>'n','|'),string_agg(case when e ? 'r' then '['||(e->>'n')||']' else '('||(e->>'n')||')' end,' ') into nombres,uso from jsonb_array_elements(o) e;
  if nombres is null then return r; end if;
  trozos := string_to_array(regexp_replace(translate(t,chr(1)||chr(2),''),'(^|\s)('||nombres||')\s*:\s*',chr(1)||'\2'||chr(2),'gi'),chr(1));
  resto := trim(coalesce(trozos[1],''));
  for i in 2..coalesce(array_length(trozos,1),1) loop
    r := r||jsonb_build_object(lower(split_part(trozos[i],chr(2),1)),trim(split_part(trozos[i],chr(2),2)));
  end loop;
  for x in select * from jsonb_array_elements(o) loop
    k := x->>'n'; tipo := x->>'t'; v := nullif(r->>k,'');
    if v is null and resto<>'' then
      if tipo in ('texto','rango') then v := resto; resto := '';
      else
        v := substring(resto from '^\S+');
        bien := case tipo when 'numero' then v ~ '^\d+$' when 'opcion' then x->'v' ? lower(v) else true end;
        if bien or x ? 'r' then resto := trim(substr(resto,length(v)+1)); else v := null; end if;
      end if;
    end if;
    if v is null then
      if x ? 'r' then raise exception 'Falta «%». Se usa así: /% %',k,cmd->>'n',uso; end if;
      r := r-k; continue;
    end if;
    if tipo='numero' then
      if v !~ '^\d{1,6}$' or v::int<(x->>'mi')::int or v::int>(x->>'ma')::int then raise exception '«%» tiene que ser un número entre % y %',k,x->>'mi',x->>'ma'; end if;
    elsif tipo='texto' then
      if char_length(v)>(x->>'ma')::int then raise exception '«%» puede tener % letras como mucho',k,x->>'ma'; end if;
    elsif tipo='opcion' then
      v := lower(v); if not x->'v' ? v then raise exception '«%» tiene que ser: %',k,(select string_agg(q,', ') from jsonb_array_elements_text(x->'v') q); end if;
    elsif tipo='usuario' then
      v := trim(leading '@' from v); id := null;
      select p.id into id from public.profiles p where p.username=lower(v) or p.id::text=lower(v)
        or (public.name_key(p.display_name)=public.name_key(v) and exists(select 1 from public.members m where m.server_id=s and m.user_id=p.id)) order by p.username=lower(v) desc limit 1;
      if id is null then raise exception 'No conozco a «%»',v; end if; v := id::text;
    elsif tipo='rango' then
      v := trim(leading '@' from v); id := null;
      select q.id into id from public.roles q where q.server_id=s and (lower(q.name)=lower(v) or q.id::text=lower(v)) order by q.position desc limit 1;
      if id is null then raise exception 'No hay ningún rango que se llame «%»',v; end if; v := id::text;
    end if;
    r := r||jsonb_build_object(k,v);
  end loop;
  return r;
end $$;

-- Escalones de castigo: aviso, silencio de 10 minutos, de 1 hora y ban
create or replace function public.bot_sanction(s uuid,u uuid,reason text) returns text language plpgsql security definer set search_path='' as $$
declare n int; hecho text;
begin
  insert into public.warnings(server_id,user_id,reason) values(s,u,left(bot_sanction.reason,200));
  select count(*) into n from public.warnings w where w.server_id=s and w.user_id=u and w.at>now()-interval '30 days';
  if n>=4 then
    insert into public.bans values(s,u) on conflict do nothing; delete from public.members where server_id=s and user_id=u; hecho := 'baneado';
  elsif n>=2 then
    update public.members set muted_until=greatest(muted_until,now()+case n when 2 then interval '10 minutes' else interval '1 hour' end) where server_id=s and user_id=u;
    hecho := case n when 2 then 'silenciado 10 minutos' else 'silenciado 1 hora' end;
  else hecho := 'avisado'; end if;
  perform public.note(s,'bot: '||hecho||' ('||left(bot_sanction.reason,100)||')',(select username from public.profiles where id=u));
  return 'Aviso '||least(n,4)||'/4: '||hecho;
end $$;
create or replace function public.bot_punish(k text,m bigint,reason text) returns void language plpgsql security definer set search_path='' as $$
declare u uuid; c uuid; s uuid; q text;
begin
  perform public.bot_ok(k);
  select coalesce(case when x.user_id=public.bot() then (x.card->>'by')::uuid end,x.user_id),x.channel_id,ch.server_id into u,c,s from public.messages x join public.channels ch on ch.id=x.channel_id where x.id=m;
  if s is null or u=public.bot() or public.is_staff(s,u) then return; end if;
  perform pg_advisory_xact_lock(hashtextextended(s::text||u::text,0));
  select username into q from public.profiles where id=u;
  delete from public.messages where id=m;
  if not exists(select 1 from public.members where server_id=s and user_id=u) then return; end if;
  -- Una ráfaga cuenta como un solo aviso
  if exists(select 1 from public.warnings w where w.server_id=s and w.user_id=u and w.at>now()-interval '1 minute') then return; end if;
  perform public.bot_say(k,c,'⚠️ @'||q||', mensaje borrao. Motivo: '||left(bot_punish.reason,100)||'. '||public.bot_sanction(s,u,bot_punish.reason)||'.');
end $$;
create or replace function public.bot_can(s uuid,u uuid) returns void language plpgsql security definer stable set search_path='' as $$
begin
  if u=auth.uid() then raise exception 'No te puedes castigar a ti mismo, hombre 😅'; end if;
  if u=public.bot() then raise exception '¿A mí? Ni de broma 😏'; end if;
  if not exists(select 1 from public.members where server_id=s and user_id=u) then raise exception 'Ese usuario no está en el servidor'; end if;
  if public.top_role(s,u)>=public.top_role(s,auth.uid()) then raise exception 'Ese usuario tiene un rango igual o más alto que el tuyo'; end if;
end $$;
create or replace function public.bot_can_role(r uuid) returns text language plpgsql security definer stable set search_path='' as $$
declare x public.roles;
begin
  select * into x from public.roles where id=r;
  if x.position>=public.top_role(x.server_id,auth.uid()) then raise exception 'El rango «%» está por encima del tuyo',x.name; end if;
  return x.name;
end $$;

create or replace function public.bot_poll(d jsonb,fin timestamptz,cerrada boolean) returns text language sql stable set search_path='' as $$
  select '📊 **'||(d->>'q')||'**'||chr(10)||string_agg(chr(10)||'**'||o||'**'||chr(10)||public.bot_bar(n,t,10)||' '||n||case when t>0 then ' ('||round(n*100.0/t)||' %)' else '' end,'' order by i)
    ||chr(10)||chr(10)||case when cerrada then '🔒 Encuesta cerrada' else 'Termina el '||public.bot_day(fin,true)||case when (d->>'m')::boolean then ' · se puede votar más de una' else '' end end||' · '||max(p)||case when max(p)=1 then ' persona' else ' personas' end
  from (select o,i,(select count(*) from jsonb_each(d->'v') e where e.value @> to_jsonb((i-1)::int)) n,(select count(*) from jsonb_each(d->'v') e,jsonb_array_elements(e.value)) t,
    (select count(*) from jsonb_each(d->'v') e where e.value<>'[]') p from jsonb_array_elements_text(d->'o') with ordinality z(o,i)) q $$;
create or replace function public.bot_raffle(d jsonb,fin timestamptz) returns text language sql stable set search_path='' as $$
  select '🎉 **SORTEO: '||(d->>'premio')||'**'||chr(10)||'¡Pulsa el botón pa participar, miarma!'||chr(10)||chr(10)||'⏰ Termina el '||public.bot_day(fin,true)||chr(10)||'👥 Participantes: **'||jsonb_array_length(d->'u')||'**'
    ||chr(10)||(d->>'n')||case when d->>'n'='1' then ' ganador' else ' ganadores' end||' · Organiza: '||(d->>'de') $$;
create or replace function public.bot_quiz(c uuid,u uuid,q jsonb) returns void language plpgsql security definer set search_path='' as $$
declare m bigint; banco jsonb := '[["¿Cuál es la capital de Andalucía?","Málaga","Sevilla","Granada","Córdoba",1],["¿Cuántos planetas tiene el sistema solar?","7","8","9","10",1],["¿En qué ciudad está la Alhambra?","Granada","Sevilla","Jaén","Almería",0],["¿Cuál es el río más largo de la península ibérica?","Ebro","Guadalquivir","Tajo","Duero",2],["¿Qué gas usan las plantas para hacer la fotosíntesis?","Oxígeno","Nitrógeno","CO₂","Helio",2],["¿Quién pintó el Guernica?","Dalí","Velázquez","Goya","Picasso",3],["¿Cuántos jugadores tiene un equipo de fútbol en el campo?","9","10","11","12",2],["¿Cuál es el animal terrestre más rápido?","León","Guepardo","Caballo","Gacela",1],["¿En qué año llegó el ser humano a la Luna?","1965","1969","1972","1980",1],["¿Cuál es el océano más grande?","Atlántico","Índico","Ártico","Pacífico",3],["¿Qué ingrediente NO lleva el gazpacho clásico?","Tomate","Pepino","Patata","Ajo",2],["¿Qué elemento químico tiene el símbolo «O»?","Oro","Osmio","Oxígeno","Ozono",2]]';
begin
  if jsonb_typeof(q->'opciones') is distinct from 'array' or jsonb_array_length(q->'opciones')<>4 or coalesce(q->>'pregunta','')='' or coalesce(q->>'correcta','') !~ '^[0-3]$' then
    q := banco->floor(random()*12)::int; q := jsonb_build_object('pregunta',q->0,'opciones',jsonb_build_array(q->1,q->2,q->3,q->4),'correcta',q->5);
  end if;
  m := public.bot_post(c,'🧠 **Trivial**'||chr(10)||'**'||left(q->>'pregunta',250)||'**'||chr(10)||(select string_agg(chr(10)||'**'||chr(64+i::int)||')** '||left(o,75),'' order by i) from jsonb_array_elements_text(q->'opciones') with ordinality z(o,i))
    ||chr(10)||chr(10)||'⏰ Tenéis 30 segundos. ¡Solo un intento por persona!',
    jsonb_build_object('by',u,'cmd','trivial','buttons',(select jsonb_agg(jsonb_build_object('id',i::text,'t',chr(65+i),'c','azul') order by i) from generate_series(0,3) i)));
  insert into public.bot_cards values(m,'trivial',jsonb_build_object('bien',(q->>'correcta')::int,'o',q->'opciones','u','[]'::jsonb),now()+interval '30 seconds');
end $$;
create or replace function public.bot_welcome(s uuid,u uuid,c uuid) returns void language sql security definer set search_path='' as $$
  select public.bot_post(c,'¡Bienvenío '||public.bot_at(u)||', miarma! 🎉 Ya somos '||(select count(*) from public.members m join public.profiles p on p.id=m.user_id where m.server_id=s and not p.is_bot)
    ||' en **'||(select name from public.servers where id=s)||'**. Échale un ojillo a las normas con /normas y, si tienes cualquier duda, mencióname y te echo una mano 😄') $$;

create or replace function public.bot_run(c uuid,t text) returns jsonb language plpgsql security definer set search_path='' as $$
declare u uuid := auth.uid(); s uuid; n text; cmd jsonb; a jsonb; v uuid; m bigint; k int; e int; q text; tarj jsonb; lim interval; r record; ops text[]; cfg public.bot_config; l text := chr(10); solo jsonb := '{}';
begin
  select server_id into s from public.channels where id=c;
  if u is null or s is null or not public.can_see(c) or not exists(select 1 from public.members where server_id=s and user_id=public.bot()) then return null; end if;
  n := lower(substring(t from '^/([^[:space:]]+)'));
  select x into cmd from jsonb_array_elements(public.bot_specs()) x where x->>'n'=n;
  if cmd is null or exists(select 1 from public.bots b,lateral unnest(string_to_array(b.commands,l)) x where b.server_id=s and lower(trim(split_part(x,'=',1)))='/'||n and public.bot_sees(b.id,c)) then return null; end if;
  if cmd ? 'p' and not public.has_perm(s,cmd->>'p') then raise exception 'No tienes permiso para usar /%',n; end if;
  if not cmd ? 's' and not public.can_write(c) then raise exception 'No puedes escribir en este canal'; end if;
  a := public.bot_args(s,cmd,trim(substr(t,length(n)+2)));
  insert into public.bot_uses(user_id,n) values(u,1) on conflict(user_id) do update set n=case when public.bot_uses.since<now()-interval '30 seconds' then 1 else public.bot_uses.n+1 end,
    since=case when public.bot_uses.since<now()-interval '30 seconds' then now() else public.bot_uses.since end returning public.bot_uses.n into k;
  if k>10 then raise exception 'Para el carro, miarma. Espera medio minuto'; end if;
  tarj := jsonb_build_object('by',u,'cmd',n); v := (a->>'usuario')::uuid; q := coalesce(a->>'motivo','Sin motivo');

  if n='ayuda' then return jsonb_build_object('t','🤖 **Lo que sé hacer, miarma**'||l||'**Hablar:** mencióname con @bot_respawn y te contesto (en andaluz, claro).'||l||'**Comandos:** escribe / y elige.'||l
    ||'**Moderación automática:** borro insultos, spam y estafas. 1.º aviso → 2.º silencio de 10 min → 3.º de 1 h → 4.º ban.'||l||l||'**Niveles:** ganas XP hablando. `/nivel` `/top`'||l||'**Juegos:** `/trivial` `/8ball` `/dado` `/moneda` `/ppt`'||l
    ||'**Útiles:** `/recordar` `/cumple` `/cumples` `/encuesta` `/userinfo` `/serverinfo` `/normas`'||l||'**Voz:** `/tts entrar` lee en voz alta el chat de la llamada'||l||'**IA:** `/resumen` `/traducir`'||l||l
    ||'**Moderadores:** `/warn` `/warns` `/quitarwarns` `/mute` `/unmute` `/kick` `/ban` `/unban` `/clear` `/sorteo`'||l||'**Admins:** `/panelroles` `/panelverificacion` `/panelticket` `/rolnivel` `/quitarrolnivel` `/probarbienvenida`');
  elsif n='normas' then
    select nullif(trim(rules),'') into q from public.bot_settings where server_id=s;
    return jsonb_build_object('t',case when q is null then 'Este servidor no tiene normas escritas, illo. Se ponen en los ajustes del servidor, en «Bot».' else '📜 **Normas de '||(select name from public.servers where id=s)||'**'||l||q end);
  elsif n='nivel' then
    v := coalesce(v,u); select coalesce(max(xp),0) into k from public.levels where server_id=s and user_id=v;
    select * into r from public.bot_level(k);
    perform public.bot_post(c,'**'||public.bot_name(v)||'** · **nivel '||r.n||'** · '||case when k>0 then 'puesto n.º '||(select count(*)+1 from public.levels where server_id=s and xp>k) else 'sin puesto' end||l||public.bot_bar(r.lleva,r.pide,12)||l||r.lleva||' / '||r.pide||' XP (total '||k||')',tarj);
  elsif n='top' then
    select string_agg(case i when 1 then '🥇' when 2 then '🥈' when 3 then '🥉' else '**'||i||'.**' end||' '||public.bot_name(user_id)||' — nivel '||(public.bot_level(xp)).n||' ('||xp||' XP)',l order by i) into q
      from (select user_id,xp,row_number() over(order by xp desc,user_id) i from public.levels where server_id=s order by xp desc limit 10) z;
    perform public.bot_post(c,coalesce('🏆 **Top de '||(select name from public.servers where id=s)||'**'||l||q,'Todavía no ha hablao nadie, ¡a darle a la lengua! 🗣️'),tarj);
  elsif n='cumple' then
    ops := regexp_match(a->>'fecha','^(\d{1,2})[/.-](\d{1,2})');
    begin if ops is null then raise exception 'x'; end if; perform make_date(2024,ops[2]::int,ops[1]::int);
    exception when others then raise exception 'Fecha no válida. Ponla así: 15/03 (día/mes)'; end;
    insert into public.birthdays(server_id,user_id,day,month) values(s,u,ops[1]::int,ops[2]::int) on conflict(server_id,user_id) do update set day=excluded.day,month=excluded.month,done=0;
    return jsonb_build_object('t','🎂 ¡Apuntao! Te felicitaré el '||ops[1]::int||'/'||ops[2]::int||'.');
  elsif n='cumples' then
    select string_agg('🎂 '||public.bot_name(user_id)||' — '||day||'/'||month||' '||case when d=0 then '**¡HOY!**' when d=1 then '(mañana)' else '(en '||d||' días)' end,l order by d) into q from (
      select b.*,(case when f>=hoy then f else public.bot_date(extract(year from hoy)::int+1,month,day) end-hoy) d from (select x.*,(now() at time zone 'Europe/Madrid')::date hoy,
        public.bot_date(extract(year from now() at time zone 'Europe/Madrid')::int,x.month,x.day) f from public.birthdays x where x.server_id=s) b order by d limit 10) z;
    perform public.bot_post(c,coalesce('**Próximos cumpleaños:**'||l||q,'Nadie ha apuntao su cumple todavía. Usa /cumple 15/03 🎂'),tarj);
  elsif n='recordar' then
    lim := public.bot_time(a->>'cuando');
    if lim is null or lim<interval '10 seconds' or lim>interval '365 days' then raise exception 'Tiempo no válido. Usa algo como 10m, 2h o 1d (máximo 1 año)'; end if;
    if (select count(*) from public.reminders where user_id=u)>=25 then raise exception 'Ya tienes 25 recordatorios pendientes'; end if;
    insert into public.reminders(user_id,channel_id,content,at) values(u,c,a->>'que',now()+lim);
    return jsonb_build_object('t','⏰ ¡Hecho! Te lo recuerdo el '||public.bot_day(now()+lim,true)||'.');
  elsif n='encuesta' then
    select array_agg(trim(x)) into ops from unnest(string_to_array(coalesce(a->>'opciones','Sí | No'),'|')) x where trim(x)<>'';
    if coalesce(array_length(ops,1),0) not between 2 and 10 then raise exception 'Pon entre 2 y 10 opciones separadas por |, ej.: Pizza | Hamburguesa'; end if;
    if exists(select 1 from unnest(ops) x where char_length(x)>55) then raise exception 'Cada opción puede tener 55 letras como mucho'; end if;
    lim := make_interval(hours=>coalesce(a->>'horas','24')::int);
    a := jsonb_build_object('q',a->>'pregunta','o',to_jsonb(ops),'m',coalesce(a->>'multiple','no')='sí','v','{}'::jsonb);
    m := public.bot_post(c,public.bot_poll(a,now()+lim,false),tarj||jsonb_build_object('buttons',(select jsonb_agg(jsonb_build_object('id',(i-1)::text,'t',o,'c','gris') order by i) from unnest(ops) with ordinality z(o,i))));
    insert into public.bot_cards values(m,'encuesta',a,now()+lim);
  elsif n='userinfo' then
    v := coalesce(v,u);
    select '👤 **'||public.bot_name(v)||'** (@'||p.username||')'||l||'Bot: '||case when p.is_bot then 'sí' else 'no' end||coalesce(l||'Cuenta creada: '||public.bot_day((to_jsonb(z)->>'created_at')::timestamptz),'')
      ||coalesce(l||'Entró al servidor: '||public.bot_day((select joined_at from public.members where server_id=s and user_id=v)),'')
      ||l||'Rangos: '||coalesce((select string_agg(o.name,', ' order by o.position desc) from public.member_roles x join public.roles o on o.id=x.role_id where x.server_id=s and x.user_id=v),'ninguno') into q
      from public.profiles p join auth.users z on z.id=p.id where p.id=v;
    perform public.bot_post(c,q,tarj);
  elsif n='serverinfo' then
    select '🏠 **'||x.name||'**'||coalesce(l||nullif(x.description,''),'')||l||'Dueño: '||public.bot_name(x.owner)||l||'Miembros: '||(select count(*) from public.members where server_id=s)
      ||l||'Canales: 💬 '||(select count(*) from public.channels where server_id=s and kind<>'voz')||' · 🔊 '||(select count(*) from public.channels where server_id=s and kind='voz')||l||'Rangos: '||(select count(*) from public.roles where server_id=s)
      ||coalesce(l||'Creado: '||public.bot_day((select min(joined_at) from public.members where server_id=s and user_id=x.owner)),'') into q from public.servers x where x.id=s;
    perform public.bot_post(c,q,tarj);
  elsif n in ('resumen','traducir','trivial') then
    select * into cfg from public.bot_config where url is not null;
    if n='trivial' and (cfg.url is null or a->>'tema' is null) then perform public.bot_quiz(c,u,null); return solo; end if;
    if cfg.url is null then raise exception 'La IA no está disponible ahora mismo'; end if;
    if (select count(*) from public.bot_jobs where user_id=u and at>now()-interval '1 hour')>=15 then raise exception 'Has usado mucho la IA. Prueba dentro de un rato'; end if;
    if n='resumen' then
      select string_agg(public.bot_name(user_id)||': '||content,l order by id) into q from (select x.id,x.user_id,x.content from public.messages x join public.profiles p on p.id=x.user_id
        where x.channel_id=c and x.content<>'' and not p.is_bot order by x.id desc limit coalesce(a->>'mensajes','50')::int) z;
      if q is null then raise exception 'No hay ná que resumir, aquí no ha hablao nadie 🦗'; end if;
      a := jsonb_build_object('texto',right(q,8000),'n',coalesce(a->>'mensajes','50'));
    end if;
    insert into public.bot_jobs(channel_id,user_id,kind,data) values(c,u,n,a) returning id into m;
    begin perform net.http_post(url:=cfg.url,body:=jsonb_build_object('orden',m),headers:=jsonb_build_object('Content-Type','application/json','x-bot-key',cfg.key));
    exception when others then raise exception 'La IA no está disponible ahora mismo'; end;
    return jsonb_build_object('t','🤔 Dame un momentillo…');
  elsif n='8ball' then
    perform public.bot_post(c,'🎱 **'||(a->>'pregunta')||'**'||l||(array['Sí, miarma, sin duda ninguna.','Ojú, pos claro que sí.','Tiene toa la pinta de que sí.','Ni de coña, illo.','Mmm… yo diría que no.','Pregúntame luego, que ahora estoy echando la siesta 😴',
      'Eso ni la Giralda lo sabe.','Seguro seguro, como que me llamo RespawnIA.','Ni lo sueñes, chiquillo.','Puede ser… o puede que no. ¡Qué intriga!','Las cartas dicen que sí, y las cartas no mienten.','Ay, mejor no te lo digo…'])[1+floor(random()*12)::int],tarj);
  elsif n='dado' then
    k := coalesce(a->>'caras','6')::int; perform public.bot_post(c,'🎲 Ha salío un **'||1+floor(random()*k)::int||'** (dado de '||k||')',tarj);
  elsif n='moneda' then perform public.bot_post(c,case when random()<0.5 then '🪙 ¡**Cara**!' else '🪙 ¡**Cruz**!' end,tarj);
  elsif n='ppt' then
    k := array_position(array['piedra','papel','tijera'],a->>'eleccion')-1; e := floor(random()*3)::int; ops := array['🪨','📄','✂️'];
    perform public.bot_post(c,public.bot_name(u)||': '||ops[k+1]||' · Yo: '||ops[e+1]||l||case (k-e+3)%3 when 0 then '¡Empate! 🤝' when 1 then '¡Me has ganao, qué arte! 🎉' else '¡Te gané, miarma! 😎' end,tarj);
  elsif n='tts' then
    if not public.can_call(c) then raise exception 'No puedes usar la voz en este canal'; end if;
    if a->>'accion'<>'saltar' then update public.channels set tts=(a->>'accion'='entrar') where id=c; end if;
    perform public.bot_post(c,case a->>'accion' when 'entrar' then '🔊 Leeré en voz alta lo que se escriba aquí a quien esté en la llamada de este canal. Para parar: /tts salir' when 'salir' then '🔇 Vale, ya me callo.' else '⏭️ Mensaje saltao.' end,tarj);
  elsif n='warn' then perform public.bot_can(s,v); q := '⚠️ '||public.bot_at(v)||': '||q||'. '||public.bot_sanction(s,v,q)||'.'; perform public.bot_post(c,q,tarj);
  elsif n='warns' then
    select string_agg(i||'. '||public.bot_day(at,true)||' — '||reason,l order by i) into q from (select at,reason,row_number() over(order by at) i from public.warnings where server_id=s and user_id=v and at>now()-interval '30 days') z;
    return jsonb_build_object('t',coalesce('📋 **Avisos de '||public.bot_name(v)||'**'||l||q,public.bot_name(v)||' está limpito, ni un aviso ✨'));
  elsif n='quitarwarns' then
    if v=u then raise exception 'No puedes borrar tus propios avisos'; end if;
    delete from public.warnings where server_id=s and user_id=v; perform public.note(s,'borrar avisos',(select username from public.profiles where id=v));
    return jsonb_build_object('t','🧽 Avisos de '||public.bot_name(v)||' borrados.');
  elsif n in ('mute','unmute') then
    perform public.bot_can(s,v); k := case n when 'mute' then coalesce(a->>'minutos','10')::int else 0 end; perform public.mute_member(s,v,k);
    perform public.bot_post(c,case when k>0 then '🤐 '||public.bot_at(v)||' silenciado '||k||' min. Motivo: '||q else '🔊 '||public.bot_at(v)||' ya puede hablar.' end,tarj);
  elsif n='kick' then
    perform public.bot_can(s,v); delete from public.members where server_id=s and user_id=v;
    perform public.bot_post(c,'👢 **'||public.bot_name(v)||'** expulsado. Motivo: '||q,tarj);
  elsif n='ban' then
    perform public.bot_can(s,v); perform public.ban_member(s,v);
    delete from public.messages x using public.channels ch where ch.id=x.channel_id and ch.server_id=s and x.user_id=v and x.created_at>now()-interval '1 hour';
    perform public.bot_post(c,'🔨 **'||public.bot_name(v)||'** baneado. Motivo: '||q,tarj);
  elsif n='unban' then
    q := lower(trim(leading '@' from a->>'id')); select b.user_id into v from public.bans b join public.profiles p on p.id=b.user_id where b.server_id=s and (p.username=q or p.id::text=q);
    if v is null then raise exception 'Ese usuario no está baneado'; end if;
    delete from public.bans where server_id=s and user_id=v; perform public.note(s,'quitar ban',(select username from public.profiles where id=v));
    return jsonb_build_object('t','✅ '||public.bot_name(v)||' ya puede volver a entrar.');
  elsif n='clear' then
    with x as (delete from public.messages where id in (select id from public.messages where channel_id=c order by id desc limit (a->>'cantidad')::int) returning 1) select count(*) into k from x;
    perform public.note(s,'borrar '||k||' mensajes',(select name from public.channels where id=c));
    return jsonb_build_object('t','🧹 He borrao '||k||case when k=1 then ' mensaje.' else ' mensajes.' end);
  elsif n='sorteo' then
    lim := public.bot_time(coalesce(a->>'duracion','1h'));
    if lim is null or lim<interval '10 seconds' or lim>interval '30 days' then raise exception 'Duración no válida. Usa algo como 30m, 2h o 1d (máximo 30 días)'; end if;
    a := jsonb_build_object('premio',a->>'premio','n',coalesce(a->>'ganadores','1')::int,'de',public.bot_name(u),'u','[]'::jsonb);
    m := public.bot_post(c,public.bot_raffle(a,now()+lim),tarj||'{"buttons":[{"id":"yo","t":"🎉 Participar","c":"verde"}]}');
    insert into public.bot_cards values(m,'sorteo',a,now()+lim);
  elsif n='panelroles' then
    select array_agg(distinct x) into ops from unnest(array[a->>'rol1',a->>'rol2',a->>'rol3',a->>'rol4',a->>'rol5']) x where x is not null;
    select '🎭 **'||(a->>'titulo')||'**'||l||'Pulsa un botón pa coger o quitarte el rango:'||string_agg(l||'• '||z.t,''),jsonb_agg(jsonb_build_object('id',z.x,'t',z.t,'c','gris')) into q,a from (select x,public.bot_can_role(x::uuid) t from unnest(ops) x) z;
    m := public.bot_post(c,q,tarj||jsonb_build_object('buttons',a)); insert into public.bot_cards values(m,'roles',to_jsonb(ops));
  elsif n='panelverificacion' then
    q := public.bot_can_role((a->>'rol')::uuid);
    m := public.bot_post(c,'✅ **Verificación**'||l||'Pulsa el botón pa verificarte y entrar al servidor. ¡Bienvenío!',tarj||'{"buttons":[{"id":"ya","t":"✅ Verificarme","c":"verde"}]}');
    insert into public.bot_cards values(m,'verificar',jsonb_build_object('rol',a->>'rol'));
    return jsonb_build_object('t','✅ Panel creado. Para que sirva, haz privados los demás canales y márcales el rango «'||q||'».');
  elsif n='panelticket' then
    m := public.bot_post(c,'🔨 **Soporte general**'||l||'✦ **¿NECESITAS AYUDA?** ✦'||l||'Pulsa el botón de la categoría que corresponda a tu situación y un miembro del equipo te atenderá lo antes posible.'||l||l||'**¿Cómo funciona?**'||l
      ||'1. Pulsa el botón de la categoría adecuada.'||l||'2. Describe tu problema en el formulario.'||l||'3. Se abrirá un canal privado solo para ti y el equipo.'||l||'4. Espera a que alguien del equipo reclame tu ticket.'||l||l
      ||'**⚠️ Recomendaciones**'||l||'• Explica tu problema con claridad y aporta pruebas.'||l||'• Trata al equipo con respeto.'||l||'• No abras varios tickets por lo mismo.'||l||l||'**⛔** El spam o abrir tickets sin motivo puede acabar en sanción.',
      tarj||'{"buttons":[{"id":"reporte","t":"🚨 Reporte","c":"rojo"},{"id":"duda","t":"⁉️ Duda","c":"azul"},{"id":"postulacion","t":"📋 Postulación","c":"verde"},{"id":"estafador","t":"🦹 Estafador","c":"rojo"}]}');
    insert into public.bot_cards values(m,'tickets');
  elsif n='rolnivel' then
    q := public.bot_can_role((a->>'rol')::uuid);
    insert into public.level_roles values(s,(a->>'nivel')::int,(a->>'rol')::uuid) on conflict(server_id,level) do update set role_id=excluded.role_id;
    return jsonb_build_object('t','✅ Quien llegue a **nivel '||(a->>'nivel')||'** recibirá el rango «'||q||'».');
  elsif n='quitarrolnivel' then
    delete from public.level_roles where server_id=s and level=(a->>'nivel')::int;
    return jsonb_build_object('t',case when found then '✅ Quitado el rango del nivel ' else 'No había ningún rango en el nivel ' end||(a->>'nivel')||'.');
  elsif n='probarbienvenida' then
    v := public.bot_place(s,'bienvenid|welcome'); if v is null then raise exception 'No encuentro ningún canal con «bienvenida» en el nombre'; end if;
    perform public.bot_welcome(s,u,v); return jsonb_build_object('t','✅ Mira el canal '||(select name from public.channels where id=v)||'.');
  end if;
  return solo;
end $$;
create or replace function public.bot_date(y int,m int,d int) returns date language sql immutable set search_path='' as $$
  select case when m=2 and d=29 and not ((y%4=0 and y%100<>0) or y%400=0) then make_date(y,3,1) else make_date(y,m,d) end $$;

create or replace function public.bot_ticket(k text) returns jsonb language sql immutable set search_path='' as $$ select ('{
"reporte":{"t":"🚨 Reporte","q":"¿A quién reportas y qué ha pasado?","i":"Explica lo que ha pasado y sube las pruebas que tengas."},
"duda":{"t":"⁉️ Duda","q":"¿Cuál es tu duda?","i":"Cuéntanos tu duda con detalle y te respondemos lo antes posible."},
"estafador":{"t":"🦹 Estafador","q":"¿Quién te ha estafado y cómo?","i":"Indica quién te ha estafado, qué ha pasado y sube todas las pruebas que tengas."},
"postulacion":{"t":"📋 Postulación","i":"Has completado el formulario para ser Helper. Un administrador lo revisará y hablará contigo aquí.","l":["¿Cuántos años tienes y cuánto tiempo llevas en el servidor?","¿Has sido helper, moderador o administrador en otro servidor? Cuéntanos tu experiencia","¿Por qué te gustaría formar parte del equipo?","¿Cuánto tiempo podrías dedicarle al servidor cada día?","¿Qué cualidades debería tener un buen helper?","Si dos miembros discuten y la cosa se pone fea, ¿cómo actuarías?","Si un amigo tuyo incumple las normas, ¿lo tratarías igual que a cualquiera? ¿Por qué?","¿Qué harías si te faltan al respeto mientras intentas ayudar?","Si no sabes resolver una duda, ¿qué harías?","¿Qué podrías aportar y por qué deberíamos elegirte a ti?"]}
}'::jsonb)->k $$;

create or replace function public.bot_press(m bigint,b text,v jsonb default null) returns jsonb language plpgsql security definer set search_path='' as $$
declare u uuid := auth.uid(); x public.messages; t public.bot_cards; s uuid; r jsonb; q text; k int; dentro boolean; l text := chr(10); cat uuid; ch uuid; cm public.bot_cards; f jsonb; n bigint;
begin
  select * into x from public.messages where id=m and user_id=public.bot();
  if u is null or x.id is null or not coalesce(public.can_see(x.channel_id),false) then raise exception 'Ese botón ya no funciona'; end if;
  select server_id into s from public.channels where id=x.channel_id;
  select * into t from public.bot_cards where message_id=m for update;
  if t.message_id is null then raise exception 'Eso ya ha terminao, illo'; end if;
  if t.ends<=now() then perform public.bot_end(m); return '{"t":"Eso ya ha terminao, illo."}'; end if;

  if t.kind='encuesta' then
    if b !~ '^\d$' or b::int>=jsonb_array_length(t.data->'o') then return null; end if;
    r := coalesce(t.data->'v'->u::text,'[]'); dentro := r @> to_jsonb(b::int);
    r := case when dentro then (select coalesce(jsonb_agg(e),'[]') from jsonb_array_elements(r) e where e<>to_jsonb(b::int)) when (t.data->>'m')::boolean then r||to_jsonb(b::int) else jsonb_build_array(b::int) end;
    t.data := jsonb_set(t.data,array['v',u::text],r); update public.bot_cards set data=t.data where message_id=m;
    update public.messages set content=public.bot_poll(t.data,t.ends,false) where id=m;
    return jsonb_build_object('t',case when dentro then 'Voto quitao.' else '✅ Has votao «'||(t.data->'o'->>b::int)||'». Pulsa otra vez pa quitarlo.' end);
  elsif t.kind='sorteo' then
    dentro := t.data->'u' ? u::text;
    t.data := jsonb_set(t.data,'{u}',case when dentro then (t.data->'u')-u::text else (t.data->'u')||to_jsonb(u::text) end); update public.bot_cards set data=t.data where message_id=m;
    update public.messages set content=public.bot_raffle(t.data,t.ends) where id=m;
    return jsonb_build_object('t',case when dentro then 'Te has salío del sorteo 👋' else '¡Apuntao! Mucha suerte, miarma 🍀 (pulsa otra vez pa salirte)' end);
  elsif t.kind='trivial' then
    if b !~ '^[0-3]$' then return null; end if;
    if t.data->'u' ? u::text then return '{"t":"Ya has respondío, ¡no hagas trampas! 😏"}'; end if;
    if b::int<>(t.data->>'bien')::int then
      update public.bot_cards set data=jsonb_set(data,'{u}',(data->'u')||to_jsonb(u::text)) where message_id=m;
      return '{"t":"❌ ¡Fallaste, miarma! Ya no puedes responder más."}';
    end if;
    perform public.bot_end(m,u); return null;
  elsif t.kind='roles' then
    if not t.data ? b then return null; end if;
    select name into q from public.roles where id=b::uuid and server_id=s; if q is null then return '{"t":"Ese rango ya no existe."}'; end if;
    delete from public.member_roles where server_id=s and user_id=u and role_id=b::uuid;
    if found then return jsonb_build_object('t','➖ Te he quitao el rango **'||q||'**.'); end if;
    insert into public.member_roles(server_id,user_id,role_id) values(s,u,b::uuid);
    return jsonb_build_object('t','➕ Te he dao el rango **'||q||'**.');
  elsif t.kind='verificar' then
    if not exists(select 1 from public.roles where id=(t.data->>'rol')::uuid and server_id=s) then return '{"t":"Ese rango ya no existe."}'; end if;
    insert into public.member_roles(server_id,user_id,role_id) values(s,u,(t.data->>'rol')::uuid) on conflict do nothing;
    return jsonb_build_object('t',case when found then '✅ ¡Verificao! Bienvenío al servidor 🎉' else 'Ya estás verificao, miarma 😉' end);
  elsif t.kind='tickets' then
    f := public.bot_ticket(b); if f is null then return null; end if;
    if exists(select 1 from public.bot_cards y join public.messages z on z.id=y.message_id join public.channels h on h.id=z.channel_id where y.kind='ticket' and h.server_id=s and y.data->>'u'=u::text and y.data->>'k'=b)
      then return jsonb_build_object('t','Ya tienes abierto un ticket de '||(f->>'t')||'. Lo verás en la lista de canales.'); end if;
    if v is null then
      return jsonb_build_object('form',jsonb_build_object('t',f->>'t','b','Abrir ticket','c',case when f ? 'l' then (select jsonb_agg(jsonb_build_object('id','p'||i,'t',e) order by i) from jsonb_array_elements_text(f->'l') with ordinality z(e,i)) else jsonb_build_array(jsonb_build_object('id','p1','t',f->>'q')) end));
    end if;
    for k in 1..coalesce(jsonb_array_length(f->'l'),1) loop
      if char_length(trim(coalesce(v->>('p'||k),'')))<2 then raise exception 'Contesta a todas las preguntas'; end if;
      if char_length(v->>('p'||k))>(case when f ? 'l' then 800 else 1000 end) then raise exception 'Una respuesta es demasiado larga'; end if;
    end loop;
    select id into cat from public.categories where server_id=s and name='🎫 Tickets' limit 1;
    if cat is null then insert into public.categories(server_id,name,position) values(s,'🎫 Tickets',900) returning id into cat; end if;
    insert into public.channels(server_id,name,category_id,private,position,topic) values(s,left(b||'-'||(select username from public.profiles where id=u),30),cat,true,900,'Ticket de '||public.bot_name(u)) returning id into ch;
    insert into public.channel_members values(ch,u);
    insert into public.channel_roles(channel_id,role_id) select ch,id from public.roles where server_id=s and (p_admin or p_messages);
    n := public.bot_post(ch,'**'||(f->>'t')||'**'||l||'Hola '||public.bot_at(u)||', gracias por abrir un ticket.'||l||(f->>'i')||case when f ? 'l' then '' else l||l||'**'||(f->>'q')||'**'||l||(v->>'p1') end||l||l||'🕐 Esperando a que alguien del equipo lo reclame',
      jsonb_build_object('by',u,'cmd','ticket','buttons','[{"id":"reclamar","t":"🙋 Reclamar ticket","c":"verde"},{"id":"cerrar","t":"🔒 Cerrar ticket","c":"rojo"}]'::jsonb));
    insert into public.bot_cards values(n,'ticket',jsonb_build_object('u',u,'k',b));
    if f ? 'l' then for k in 1..jsonb_array_length(f->'l') loop perform public.bot_post(ch,'**'||k||'. '||(f->'l'->>(k-1))||'**'||l||(v->>('p'||k))); end loop; end if;
    select string_agg(public.bot_at(z.i),' ') into q from (select owner i from public.servers where id=s union select mr.user_id from public.member_roles mr join public.roles o on o.id=mr.role_id where mr.server_id=s and (o.p_admin or o.p_messages) limit 8) z where z.i<>u;
    if q is not null then perform public.bot_post(ch,'🔔 '||q); end if;
    return jsonb_build_object('t','✅ Tu ticket está abierto.','ir',ch);
  elsif t.kind='ticket' then
    dentro := public.is_staff(s,u);
    if b='reclamar' then
      if not dentro then return '{"t":"Solo el equipo puede reclamar tickets, miarma."}'; end if;
      if t.data ? 'r' then return null; end if;
      update public.bot_cards set data=data||jsonb_build_object('r',u) where message_id=m;
      update public.messages set content=replace(content,'🕐 Esperando a que alguien del equipo lo reclame','🙋 Reclamado por '||public.bot_name(u)),card=jsonb_set(card,'{buttons,0}',jsonb_build_object('id','reclamar','t','Reclamado por '||public.bot_name(u),'c','gris','off',true)) where id=m;
      perform public.bot_post(x.channel_id,'🙋 **'||public.bot_name(u)||'** se encarga de este ticket. '||public.bot_at((t.data->>'u')::uuid)||', ahora te atiende.'); return null;
    elsif b='cerrar' then
      if not dentro and t.data->>'u'<>u::text then return '{"t":"Solo puede cerrarlo quien lo abrió o el equipo."}'; end if;
      if v is null then return '{"form":{"t":"¿Cerrar el ticket?","n":"Se borrará el canal con todos sus mensajes.","b":"Cerrar ticket","c":[]}}'; end if;
      delete from public.channels where id=x.channel_id; return '{"t":"🔒 Ticket cerrado."}';
    end if;
  end if;
  return null;
end $$;

-- Cierra una encuesta, un sorteo o un trivial
create or replace function public.bot_end(m bigint,g uuid default null) returns void language plpgsql security definer set search_path='' as $$
declare t public.bot_cards; x public.messages; q text; sol text;
begin
  delete from public.bot_cards where message_id=m and kind in ('encuesta','sorteo','trivial') returning * into t; if t.message_id is null then return; end if;
  select * into x from public.messages where id=m;
  if t.kind='encuesta' then
    update public.messages set content=public.bot_poll(t.data,t.ends,true),card=card-'buttons' where id=m;
  elsif t.kind='sorteo' then
    select string_agg(public.bot_at(e::uuid),', ') into q from (select e from jsonb_array_elements_text(t.data->'u') e join public.profiles p on p.id=e::uuid order by random() limit (t.data->>'n')::int) z;
    update public.messages set content='🎉 **SORTEO: '||(t.data->>'premio')||'**'||chr(10)||coalesce('🏆 Ganadores: '||q||chr(10)||'👥 Participaron: '||jsonb_array_length(t.data->'u'),'Ná, no se apuntó nadie 😢'),card=card-'buttons' where id=m;
    perform public.bot_post(x.channel_id,coalesce('🎊 ¡Enhorabuena '||q||'! Te has llevao **'||(t.data->>'premio')||'**. ¡Qué arte!','El sorteo de **'||(t.data->>'premio')||'** se ha quedao desierto, nadie se apuntó 😢'));
  else
    sol := chr(65+(t.data->>'bien')::int)||') '||(t.data->'o'->>(t.data->>'bien')::int);
    update public.messages set card=jsonb_set(card,'{buttons}',(select jsonb_agg(e||jsonb_build_object('off',true,'c',case when e->>'id'=t.data->>'bien' then 'verde' else 'gris' end) order by e->>'id') from jsonb_array_elements(card->'buttons') e)) where id=m;
    perform public.bot_post(x.channel_id,case when g is null then '⏰ ¡Se acabó el tiempo! Nadie acertó. Era **'||sol||'**.' else '🏆 ¡'||public.bot_at(g)||' lo ha clavao! La respuesta era **'||sol||'**. ¡Qué cabeza tiene!' end);
  end if;
end $$;

-- Lo que toca hacer a su hora: cierres, recordatorios y cumpleaños
create or replace function public.bot_tick() returns void language plpgsql security definer set search_path='' as $$
declare r record; c uuid; hoy timestamp := now() at time zone 'Europe/Madrid';
begin
  for r in select message_id from public.bot_cards where ends<=now() for update skip locked loop
    begin perform public.bot_end(r.message_id); exception when others then delete from public.bot_cards where message_id=r.message_id; end;
  end loop;
  for r in delete from public.reminders where at<=now() returning * loop
    begin perform public.bot_post(r.channel_id,'⏰ '||public.bot_at(r.user_id)||', que me dijiste que te recordara: **'||r.content||'**',jsonb_build_object('by',r.user_id,'cmd','recordar'))
      where exists(select 1 from public.channels ch join public.members me on me.server_id=ch.server_id where ch.id=r.channel_id and me.user_id=r.user_id); exception when others then null; end;
  end loop;
  if extract(hour from hoy)>=9 then
    for r in update public.birthdays set done=extract(year from hoy) where done<>extract(year from hoy) and public.bot_date(extract(year from hoy)::int,month,day)=hoy::date returning * loop
      c := coalesce(public.bot_place(r.server_id,'cumple'),(select id from public.channels where server_id=r.server_id and kind='texto' and not private and not readonly order by position limit 1));
      if c is not null and exists(select 1 from public.members where server_id=r.server_id and user_id=r.user_id) then
        perform public.bot_post(c,'🎂 ¡Hoy es el cumple de '||public.bot_at(r.user_id)||'! Felicidades, miarma, que cumplas muchísimos más 🎉🥳'); end if;
    end loop;
  end if;
  delete from public.bot_jobs where at<now()-interval '1 day';
end $$;

-- Niveles: de 15 a 25 XP por mensaje, una vez por minuto como mucho
create or replace function public.bot_xp() returns trigger language plpgsql security definer set search_path='' as $$
declare s uuid; antes int; k int; r record;
begin
  select ch.server_id into s from public.channels ch join public.bot_settings b on b.server_id=ch.server_id and b.levels join public.members me on me.server_id=ch.server_id and me.user_id=public.bot() where ch.id=new.channel_id;
  if s is null or (select is_bot from public.profiles where id=new.user_id) then return null; end if;
  k := 15+floor(random()*11)::int;
  insert into public.levels(server_id,user_id,xp) values(s,new.user_id,k) on conflict(server_id,user_id) do update set xp=public.levels.xp+k,last=now() where public.levels.last<now()-interval '1 minute' returning xp-k into antes;
  if antes is null or (public.bot_level(antes+k)).n=(public.bot_level(antes)).n then return null; end if;
  k := (public.bot_level(antes+k)).n;
  for r in select role_id from public.level_roles where server_id=s and level<=k loop insert into public.member_roles(server_id,user_id,role_id) values(s,new.user_id,r.role_id) on conflict do nothing; end loop;
  perform public.bot_post(coalesce(public.bot_place(s,'nivel|lvl|level'),new.channel_id),'🎉 ¡Olé '||public.bot_at(new.user_id)||'! Has subío a **nivel '||k||'**. ¡Qué arte tienes, miarma!');
  return null;
exception when others then return null;
end $$;
drop trigger if exists bot_xp on public.messages;
create trigger bot_xp after insert on public.messages for each row execute function public.bot_xp();
create or replace function public.bot_hello() returns trigger language plpgsql security definer set search_path='' as $$
declare c uuid := public.bot_place(new.server_id,'bienvenid|welcome');
begin
  if c is not null and not (select is_bot from public.profiles where id=new.user_id) and (select welcome from public.bot_settings where server_id=new.server_id)
    and exists(select 1 from public.members where server_id=new.server_id and user_id=public.bot()) then perform public.bot_welcome(new.server_id,new.user_id,c); end if;
  return null;
exception when others then return null;
end $$;
drop trigger if exists bot_hello on public.members;
create trigger bot_hello after insert on public.members for each row execute function public.bot_hello();

-- Comandos con IA: el servidor del bot pide el encargo y devuelve el resultado
create or replace function public.bot_job(k text,j bigint) returns jsonb language plpgsql security definer set search_path='' as $$
declare r jsonb;
begin
  perform public.bot_ok(k);
  update public.bot_jobs set done=true where id=j and not done returning jsonb_build_object('tipo',kind,'datos',data) into r; return r;
end $$;
create or replace function public.bot_job_end(k text,j bigint,t text) returns void language plpgsql security definer set search_path='' as $$
declare r public.bot_jobs; q jsonb;
begin
  perform public.bot_ok(k);
  select * into r from public.bot_jobs where id=j and done; if not found then return; end if;
  if r.kind='trivial' then
    begin q := substring(t from '\{.*\}')::jsonb; exception when others then q := null; end;
    perform public.bot_quiz(r.channel_id,r.user_id,q);
  else
    perform public.bot_post(r.channel_id,case when coalesce(t,'')='' then 'Ojú, illo, que estoy reventao… prueba en un ratillo 😴' when r.kind='resumen' then '📝 **Resumen de los últimos '||(r.data->>'n')||' mensajes:**'||chr(10)||t
      else '🌍 **Traducción ('||coalesce(r.data->>'idioma','español')||'):**'||chr(10)||t end,jsonb_build_object('by',r.user_id,'cmd',r.kind));
  end if;
end $$;

-- @todos avisa a todo el canal. Lo decide el servidor: nadie puede marcarlo a mano
alter table public.servers add column if not exists everyone_open boolean not null default true;
grant update(everyone_open) on public.servers to authenticated;
alter table public.messages add column if not exists everyone boolean not null default false;
create or replace function public.names_all(c uuid,u uuid,t text) returns boolean language sql security definer stable set search_path='' as $$
  select t ~* '(^|[^a-z0-9_.@])@(todos|everyone)($|[^a-z0-9_])' and exists(select 1 from public.channels ch join public.servers s on s.id=ch.server_id
    where ch.id=c and (s.everyone_open or public.is_staff(s.id,u))) and not exists(select 1 from public.profiles where id=u and is_bot) $$;
revoke execute on function public.names_all(uuid,uuid,text) from public,anon,authenticated;
create or replace function public.on_message() returns trigger language plpgsql security definer set search_path='' as $$
declare espera int; srv uuid;
begin
  if tg_op='UPDATE' then
    if old.user_id=public.bot() then new.edited_at := old.edited_at; return new; end if;
    new.card := null;
    if new.content is distinct from old.content then
      new.edited_at := case when old.content like '📞 %' and new.content like '📞 %' then old.edited_at else now() end;
    else new.edited_at := old.edited_at; end if;
    new.everyone := case when new.content is distinct from old.content then public.names_all(new.channel_id,new.user_id,new.content) else old.everyone end;
    return new;
  end if;
  new.everyone := false;
  if new.user_id=public.bot() then return new; end if;
  new.card := null; new.everyone := public.names_all(new.channel_id,new.user_id,new.content);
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

-- También modera lo que alguien hace decir al bot con un comando
create or replace function public.bot_context(k text,m bigint) returns jsonb language plpgsql security definer set search_path='' as $$
declare x public.messages; ch public.channels; aj public.bot_settings; bot uuid := public.bot(); mo boolean; re boolean; suyo boolean; de uuid;
begin
  perform public.bot_ok(k);
  select * into x from public.messages where id=m; if not found or x.content='' then return null; end if;
  suyo := x.user_id=bot; de := case when suyo then (x.card->>'by')::uuid else x.user_id end; if de is null then return null; end if;
  select * into ch from public.channels where id=x.channel_id and server_id is not null; if not found then return null; end if;
  if not exists(select 1 from public.members where server_id=ch.server_id and user_id=bot) then return null; end if;
  select * into aj from public.bot_settings where server_id=ch.server_id;
  mo := aj.moderate and not public.is_staff(ch.server_id,de) and not (select is_bot from public.profiles where id=de);
  re := not suyo and aj.answer and x.edited_at is null and x.content ~* '(^|[^a-z0-9_])@bot_respawn($|[^a-z0-9_])'
    and (select count(*) from public.messages where user_id=bot and channel_id=ch.id and created_at>now()-interval '1 minute')<8;
  if not mo and not re then return null; end if;
  return jsonb_build_object('canal',ch.id,'servidor',(select name from public.servers where id=ch.server_id),
    'autor',public.bot_name(de),'texto',x.content,'moderar',mo,'responder',re,'normas',aj.rules,
    'recientes',case when suyo then 1 else (select count(*) from public.messages y join public.channels c on c.id=y.channel_id where c.server_id=ch.server_id and y.user_id=x.user_id and y.id<=x.id and y.created_at>x.created_at-interval '6 seconds') end,
    'iguales',case when suyo then 1 else (select count(*) from public.messages y join public.channels c on c.id=y.channel_id where c.server_id=ch.server_id and y.user_id=x.user_id and y.id<=x.id and y.content=x.content and y.created_at>x.created_at-interval '6 seconds') end,
    'historial',case when re then coalesce((select jsonb_agg(jsonb_build_object('bot',h.user_id=bot,'autor',h.username,'texto',left(h.content,500)) order by h.id)
      from (select y.id,y.user_id,y.content,p.username from public.messages y join public.profiles p on p.id=y.user_id
        where y.channel_id=ch.id and y.id<x.id and y.content<>'' order by y.id desc limit 10) h),'[]') else '[]'::jsonb end);
end $$;
create or replace function public.call_bot() returns trigger language plpgsql security definer set search_path='' as $$
declare cfg public.bot_config;
begin
  if (select is_bot from public.profiles where id=new.user_id) and (new.user_id<>public.bot() or tg_op='UPDATE' or coalesce(new.card->>'cmd','') not in ('encuesta','8ball','sorteo','traducir','recordar','panelroles')) then return null; end if;
  select * into cfg from public.bot_config where url is not null; if not found then return null; end if;
  if not exists(select 1 from public.channels ch join public.members me on me.server_id=ch.server_id
    where ch.id=new.channel_id and me.user_id=public.bot())
    and not exists(select 1 from public.channels ch join public.bots b on b.server_id=ch.server_id where ch.id=new.channel_id and b.ai) then return null; end if;
  perform net.http_post(url:=cfg.url,body:=jsonb_build_object('id',new.id),headers:=jsonb_build_object('Content-Type','application/json','x-bot-key',cfg.key));
  return null;
exception when others then return null;
end $$;

do $$ declare f record; begin
  for f in select p.oid::regprocedure n from pg_proc p join pg_namespace s on s.oid=p.pronamespace where s.nspname='public'
    and p.proname in ('bot_name','bot_at','bot_post','bot_place','bot_args','bot_sanction','bot_can','bot_can_role','bot_quiz','bot_welcome','bot_end','bot_tick','bot_xp','bot_hello','bot_run','bot_press','bot_menu') loop
    execute format('revoke execute on function %s from public, anon, authenticated',f.n);
  end loop;
end $$;
grant execute on function public.bot_run(uuid,text), public.bot_press(bigint,text,jsonb), public.bot_menu(uuid) to authenticated;

commit;
do $$ begin create extension if not exists pg_net; exception when others then raise notice 'Activa pg_net en Database > Extensions'; end $$;
do $$ begin create extension if not exists pg_cron; exception when others then raise notice 'Activa pg_cron en Database > Extensions'; end $$;
-- Lo último de cada conversación privada, para la lista de mensajes. Manda la RLS de quien llama
create or replace function public.last_messages() returns table(channel_id uuid,id bigint,user_id uuid,content text,file_name text,file_type text,created_at timestamptz)
  language sql stable security invoker set search_path='' as $$
  select c.id,m.id,m.user_id,left(m.content,400),m.file_name,m.file_type,m.created_at from public.channels c
    cross join lateral (select * from public.messages x where x.channel_id=c.id order by x.id desc limit 1) m where c.server_id is null $$;
revoke execute on function public.last_messages() from public, anon;
grant execute on function public.last_messages() to authenticated;
-- Cifras para la página de presentación: solo totales, nunca quién. «Activas» = con la sesión renovada en la última hora
create or replace function public.site_stats() returns json language plpgsql security definer stable set search_path='' as $$
declare a int := 0;
begin
  begin select count(distinct user_id) into a from auth.sessions where coalesce(refreshed_at at time zone 'utc',created_at)>now()-interval '65 minutes';
  exception when others then a := 0; end;
  return json_build_object('personas',(select count(*) from public.profiles where not is_bot),'activas',a,'mensajes',(select count(*) from public.messages));
end $$;
revoke execute on function public.site_stats() from public;
grant execute on function public.site_stats() to anon, authenticated;

-- ============================================================
-- 5.0: grupos de amigos, privacidad, notas y cuenta
-- ============================================================
begin;
set local lock_timeout='5s';

-- Un grupo es un canal sin servidor y sin los dos de un chat privado
alter table public.channels
  add column if not exists title text not null default '' check (char_length(title)<=40),
  add column if not exists icon_path text check (char_length(icon_path)<=200),
  add column if not exists owner uuid references public.profiles on delete set null,
  add column if not exists max_people int not null default 0 check (max_people between 0 and 99);
grant update(max_people) on public.channels to authenticated;
create index if not exists channels_dueno on public.channels(owner) where owner is not null;
create table if not exists public.group_members(
  id bigint generated always as identity primary key,
  channel_id uuid not null references public.channels on delete cascade,
  user_id uuid not null references public.profiles on delete cascade,
  joined_at timestamptz not null default clock_timestamp(),
  unique(channel_id,user_id)
);
create index if not exists group_members_usuario on public.group_members(user_id);
create or replace function public.in_group(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.group_members where channel_id=c and user_id=auth.uid()) $$;
alter table public.group_members enable row level security;
revoke all on public.group_members from anon, authenticated;
grant select on public.group_members to authenticated;
drop policy if exists gm1 on public.group_members;
create policy gm1 on public.group_members for select to authenticated using (public.in_group(channel_id));

create or replace function public.can_see(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.channels ch where ch.id=c and case when ch.server_id is null
    then auth.uid() in (ch.dm_a,ch.dm_b) or public.in_group(ch.id) else public.see_channel(ch.server_id,ch.id,ch.private) end) $$;
drop policy if exists c1 on public.channels;
create policy c1 on public.channels for select to authenticated using (case when server_id is null
  then auth.uid() in (dm_a,dm_b) or public.in_group(id) else public.see_channel(server_id,id,private) end);
create or replace function public.friends(a uuid,b uuid) returns boolean language sql security definer stable set search_path='' as $$
  select exists(select 1 from public.friendships f where f.accepted
    and least(f.requester,f.addressee)=least(a,b) and greatest(f.requester,f.addressee)=greatest(a,b)) $$;
create or replace function public.can_write(c uuid) returns boolean language sql security definer stable set search_path='' as $$
  select public.can_see(c) and exists(select 1 from public.channels ch where ch.id=c and case
    when ch.server_id is null then ch.dm_a is null or public.friends(ch.dm_a,ch.dm_b)
    else not public.is_muted(ch.server_id)
      and ((not ch.readonly and ch.kind<>'anuncios') or public.has_perm(ch.server_id,'messages')) end) $$;
-- En los chats privados y en los grupos puede fijar cualquiera de los que están
create or replace function public.pin_message(m bigint,v boolean) returns void language plpgsql security definer set search_path='' as $$
declare c uuid;
begin
  select channel_id into c from public.messages where id=m;
  if not coalesce(public.can_moderate(c) or (public.can_write(c) and (select server_id is null from public.channels where id=c)),false) then raise exception 'No tienes permiso'; end if;
  update public.messages set pinned=v where id=m;
end $$;
create or replace function public.names_all(c uuid,u uuid,t text) returns boolean language sql security definer stable set search_path='' as $$
  select t ~* '(^|[^a-z0-9_.@])@(todos|everyone)($|[^a-z0-9_])' and exists(select 1 from public.channels ch left join public.servers s on s.id=ch.server_id
    where ch.id=c and case when ch.server_id is null then ch.dm_a is null else s.everyone_open or public.is_staff(s.id,u) end)
    and not exists(select 1 from public.profiles where id=u and is_bot) $$;

-- Privacidad: quién puede pedirte amistad y si te pueden meter en grupos
create table if not exists public.privacy(
  user_id uuid primary key default auth.uid() references public.profiles on delete cascade,
  requests text not null default 'todos' check (requests in ('todos','conocidos','nadie')),
  groups boolean not null default true
);
-- Notas: lo que apuntas de alguien, solo para ti
create table if not exists public.notes(
  user_id uuid not null default auth.uid() references public.profiles on delete cascade,
  about uuid not null references public.profiles on delete cascade,
  content text not null check (char_length(content) between 1 and 500),
  primary key(user_id,about)
);
create index if not exists notes_sobre on public.notes(about);
do $$ declare t text; begin
  foreach t in array array['privacy','notes'] loop
    execute format('alter table public.%I enable row level security',t);
    execute format('revoke all on public.%I from anon, authenticated',t);
    execute format('grant select,insert,update,delete on public.%I to authenticated',t);
    execute format('drop policy if exists mio on public.%I',t);
    execute format('create policy mio on public.%I for all to authenticated using (user_id=auth.uid()) with check (user_id=auth.uid())',t);
  end loop;
end $$;
create or replace function public.friends_of(u uuid) returns setof uuid language sql security definer stable set search_path='' as $$
  select case when requester=u then addressee else requester end from public.friendships where accepted and u in (requester,addressee) $$;
create or replace function public.can_befriend(u uuid) returns boolean language sql security definer stable set search_path='' as $$
  select not exists(select 1 from public.blocks where (user_id=auth.uid() and blocked=u) or (user_id=u and blocked=auth.uid()))
    and case coalesce((select requests from public.privacy where user_id=u),'todos') when 'todos' then true when 'nadie' then false
      else exists(select 1 from public.members a join public.members b on b.server_id=a.server_id where a.user_id=auth.uid() and b.user_id=u)
        or exists(select public.friends_of(auth.uid()) intersect select public.friends_of(u)) end $$;
-- Amigos en común; quien te ha bloqueado no enseña los suyos
create or replace function public.in_common(u uuid) returns uuid[] language sql security definer stable set search_path='' as $$
  select coalesce(array_agg(x),'{}') from (select public.friends_of(auth.uid()) intersect select public.friends_of(u)) t(x)
  where not exists(select 1 from public.blocks where user_id=u and blocked=auth.uid()) $$;

-- Grupos: hasta 10 personas, y cada uno solo mete a sus amigos
create or replace function public.group_put(g uuid,people uuid[],verb text) returns void language plpgsql security definer set search_path='' as $$
declare l uuid[]; no text; yo uuid := auth.uid(); n text[];
begin
  select array_agg(distinct x) into l from unnest(people) x where x is not null and x<>yo and not exists(select 1 from public.group_members where channel_id=g and user_id=x);
  if l is null then raise exception 'Elige al menos a un amigo'; end if;
  if cardinality(l)+(select count(*) from public.group_members where channel_id=g)>10 then raise exception 'En un grupo caben 10 personas como mucho'; end if;
  if exists(select 1 from unnest(l) x where not public.friends(yo,x)) then raise exception 'Solo puedes añadir a tus amigos'; end if;
  select public.bot_name(user_id) into no from public.privacy where user_id=any(l) and not groups limit 1;
  if no is not null then raise exception '% no quiere que le añadan a grupos',no; end if;
  insert into public.group_members(channel_id,user_id) select g,x from unnest(l) x;
  select array_agg(public.bot_name(x)) into n from unnest(l) x;
  insert into public.messages(channel_id,user_id,content) values(g,yo,'👥 '||verb||' '||case when cardinality(n)=1 then n[1] else array_to_string(n[1:cardinality(n)-1],', ')||' y '||n[cardinality(n)] end);
end $$;
create or replace function public.create_group(people uuid[],title text default '') returns uuid language plpgsql security definer set search_path='' as $$
declare g uuid; yo uuid := auth.uid();
begin
  if yo is null then raise exception 'sin sesión'; end if;
  perform pg_advisory_xact_lock(hashtextextended(yo::text,5));
  if (select count(*) from public.group_members where user_id=yo)>=100 then raise exception 'Ya estás en 100 grupos: sal de alguno antes de crear otro'; end if;
  insert into public.channels(name,title,owner) values('grupo',left(trim(coalesce(create_group.title,'')),40),yo) returning id into g;
  insert into public.group_members(channel_id,user_id) values(g,yo);
  perform public.group_put(g,people,'ha creado el grupo con');
  return g;
end $$;
-- Bloquea la fila del grupo para que dos cambios a la vez no se pisen
create or replace function public.group_mine(g uuid,manda boolean) returns void language plpgsql security definer set search_path='' as $$
declare d uuid;
begin
  select owner into d from public.channels where id=g and server_id is null and dm_a is null for update;
  if not public.in_group(g) then raise exception 'No estás en ese grupo'; end if;
  if manda and d is distinct from auth.uid() then raise exception 'Solo puede hacerlo quien lleva el grupo'; end if;
end $$;
create or replace function public.add_to_group(g uuid,people uuid[]) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.group_mine(g,false);
  perform public.group_put(g,people,'ha añadido a');
end $$;
create or replace function public.leave_group(g uuid,quiet boolean default false) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.group_mine(g,false);
  if not coalesce(quiet,false) then insert into public.messages(channel_id,user_id,content) values(g,auth.uid(),'👥 ha salido del grupo'); end if;
  delete from public.group_members where channel_id=g and user_id=auth.uid();
end $$;
create or replace function public.kick_from_group(g uuid,u uuid) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.group_mine(g,true);
  if u=auth.uid() then raise exception 'Para irte, sal del grupo'; end if;
  delete from public.group_members where channel_id=g and user_id=u;
  if found then insert into public.messages(channel_id,user_id,content) values(g,auth.uid(),'👥 ha sacado del grupo a '||public.bot_name(u)); end if;
end $$;
create or replace function public.give_group(g uuid,u uuid) returns void language plpgsql security definer set search_path='' as $$
begin
  perform public.group_mine(g,true);
  if not exists(select 1 from public.group_members where channel_id=g and user_id=u) then raise exception 'Esa persona no está en el grupo'; end if;
  update public.channels set owner=u where id=g;
  insert into public.messages(channel_id,user_id,content) values(g,auth.uid(),'👥 ha dejado el grupo a cargo de '||public.bot_name(u));
end $$;
create or replace function public.edit_group(g uuid,title text,icon text default null) returns void language plpgsql security definer set search_path='' as $$
declare t text := left(trim(coalesce(edit_group.title,'')),40); i text := nullif(edit_group.icon,''); x public.channels;
begin
  perform public.group_mine(g,false);
  select * into x from public.channels where id=g;
  if i is distinct from x.icon_path and i is not null and i !~ ('^'||auth.uid()||'/[A-Za-z0-9._-]{1,120}$') then raise exception 'Esa imagen no vale'; end if;
  update public.channels set title=t,icon_path=i where id=g;
  if t<>x.title then insert into public.messages(channel_id,user_id,content) values(g,auth.uid(),case when t='' then '👥 ha quitado el nombre del grupo' else '👥 ha llamado al grupo «'||t||'»' end); end if;
  if i is distinct from x.icon_path then insert into public.messages(channel_id,user_id,content) values(g,auth.uid(),'👥 ha cambiado la imagen del grupo'); end if;
end $$;
-- Si se va quien lo lleva, pasa al más antiguo; sin nadie, el grupo se borra
create or replace function public.on_group_left() returns trigger language plpgsql security definer set search_path='' as $$
declare otro uuid;
begin
  select user_id into otro from public.group_members where channel_id=old.channel_id order by joined_at,id limit 1;
  if otro is null then delete from public.channels where id=old.channel_id and server_id is null and dm_a is null;
  else update public.channels set owner=otro where id=old.channel_id and (owner is null or owner=old.user_id); end if;
  return null;
end $$;
drop trigger if exists on_group_left on public.group_members;
create trigger on_group_left after delete on public.group_members for each row execute function public.on_group_left();

-- Desde cuándo está cada uno y desde cuándo sois amigos
alter table public.profiles add column if not exists created_at timestamptz;
alter table public.profiles alter column created_at set default now();
alter table public.friendships add column if not exists since timestamptz;
create or replace function public.on_friend() returns trigger language plpgsql set search_path='' as $$
begin
  new.since := case when not new.accepted then null when tg_op='UPDATE' and old.accepted then old.since else now() end;
  return new;
end $$;
drop trigger if exists on_friend on public.friendships;
create trigger on_friend before insert or update on public.friendships for each row execute function public.on_friend();

-- Servidores: pasarlo a otra persona, banear con motivo y qué avisa de serie
alter table public.servers add column if not exists notify text not null default 'todos' check (notify in ('todos','menciones'));
grant update(notify) on public.servers to authenticated;
alter table public.bans add column if not exists reason text not null default '' check (char_length(reason)<=200);
create or replace function public.transfer_server(s uuid,u uuid) returns void language plpgsql security definer set search_path='' as $$
begin
  perform 1 from public.servers where id=s and owner=auth.uid() for update;
  if not found then raise exception 'Solo puede hacerlo quien creó el servidor'; end if;
  if not exists(select 1 from public.members m join public.profiles p on p.id=m.user_id where m.server_id=s and m.user_id=u and not p.is_bot) then raise exception 'Esa persona no está en el servidor'; end if;
  update public.servers set owner=u where id=s;
  perform public.note(s,'pasar servidor',(select username from public.profiles where id=u));
end $$;
drop function if exists public.ban_member(uuid,uuid);
create or replace function public.ban_member(s uuid,u uuid,reason text default '',hours int default 0) returns void language plpgsql security definer set search_path='' as $$
begin
  if not coalesce(public.has_perm(s,'ban') and public.top_role(s,u)<public.top_role(s,auth.uid()),false)
    then raise exception 'No tienes permiso'; end if;
  insert into public.bans(server_id,user_id,reason) values(s,u,left(coalesce(ban_member.reason,''),200)) on conflict(server_id,user_id) do update set reason=excluded.reason;
  delete from public.members where server_id=s and user_id=u;
  if hours>0 then
    delete from public.messages m using public.channels c where c.id=m.channel_id and c.server_id=s and m.user_id=u and m.created_at>now()-make_interval(hours=>least(hours,168));
  end if;
  perform public.note(s,'banear',(select username from public.profiles where id=u)||case when coalesce(ban_member.reason,'')<>'' then ': '||left(ban_member.reason,200) else '' end);
end $$;

-- Cuenta: dónde está abierta y borrarla del todo
create or replace function public.my_sessions() returns table(id uuid,created_at timestamptz,used_at timestamptz,agent text,mine boolean)
  language sql security definer stable set search_path='' as $$
  select s.id,s.created_at,coalesce(s.refreshed_at at time zone 'utc',s.created_at),left(coalesce(s.user_agent,''),300),s.id::text=coalesce(auth.jwt()->>'session_id','')
  from auth.sessions s where s.user_id=auth.uid() order by 3 desc limit 50 $$;
create or replace function public.end_session(s uuid) returns void language sql security definer set search_path='' as $$
  delete from auth.sessions where id=s and user_id=auth.uid() $$;
create or replace function public.delete_account(password text) returns void language plpgsql security definer set search_path='' as $$
declare h text; yo uuid := auth.uid();
begin
  select encrypted_password into h from auth.users where id=yo;
  if h is null or h<>extensions.crypt(coalesce(password,''),h) then perform pg_sleep(1); raise exception 'La contraseña no es correcta'; end if;
  if exists(select 1 from public.servers where owner=yo) then raise exception 'Antes tienes que pasar a otra persona o borrar los servidores que son tuyos'; end if;
  delete from auth.users where id=yo;
end $$;

do $$ declare f record; begin
  for f in select p.oid::regprocedure n,p.proname in ('friends','friends_of','group_put','group_mine','on_group_left','names_all') interna from pg_proc p join pg_namespace s on s.oid=p.pronamespace where s.nspname='public'
    and p.proname in ('friends','friends_of','group_put','group_mine','on_group_left','names_all','in_common','create_group','add_to_group','leave_group','kick_from_group','give_group','edit_group','transfer_server','ban_member','my_sessions','end_session','delete_account') loop
    execute format('revoke execute on function %s from public, anon, authenticated',f.n);
    if not f.interna then execute format('grant execute on function %s to authenticated',f.n); end if;
  end loop;
end $$;
do $$ begin
  if not exists(select 1 from pg_publication_tables where pubname='supabase_realtime' and schemaname='public' and tablename='group_members')
  then alter publication supabase_realtime add table public.group_members; end if;
end $$;
commit;
update public.profiles p set created_at=u.created_at from auth.users u where u.id=p.id and p.created_at is distinct from u.created_at and u.created_at is not null;
-- Los bots no están en auth.users: sin fecha, la app no podía leer ningún perfil.
update public.profiles p set created_at=coalesce((select min(m.created_at) from public.messages m where m.user_id=p.id),now()) where p.created_at is null;
alter table public.profiles alter column created_at set not null;

-- Nada de esto hace falta sin haber entrado.
do $$ declare f record; begin
  for f in select p.oid::regprocedure as n from pg_proc p join pg_namespace s on s.oid=p.pronamespace where s.nspname='public' and p.proname in
    ('can_befriend','can_call','can_moderate','can_react','can_see','can_write','create_bot','create_invite','create_server','delete_bot','edit_bot','has_perm','in_group','is_member','is_muted','is_staff','join_server','mute_member','new_invite','open_dm','pin_message','see_channel','top_role') loop
    execute format('revoke execute on function %s from public, anon',f.n);
    execute format('grant execute on function %s to authenticated',f.n);
  end loop;
end $$;
do $$ begin
  perform cron.schedule('respawn','15 seconds','select public.bot_tick()');
  perform cron.schedule('respawn-limpieza','0 4 * * *','delete from cron.job_run_details where start_time<now()-interval ''1 day''');
exception when others then raise notice 'Sin pg_cron no hay recordatorios, sorteos ni cumpleaños'; end $$;

-- ---------- servidor intermedio de llamadas (Cloudflare TURN) ----------
-- La clave se pone una vez:  update public.relevo_config set clave='<id>', secreto='<token>';
create table if not exists public.relevo_config(id boolean primary key default true check(id),clave text,secreto text,ice jsonb,hasta timestamptz,intento timestamptz);
insert into public.relevo_config default values on conflict do nothing;
alter table public.relevo_config enable row level security;
revoke all on public.relevo_config from anon, authenticated;
do $$ begin create extension if not exists http with schema extensions; exception when others then raise notice 'Activa http en Database > Extensions'; end $$;
-- Datos temporales (24 h) para quien ha entrado; se piden como mucho una vez cada 12 h y sirven para todos.
create or replace function public.relevo() returns jsonb language plpgsql security definer set search_path='' as $$
declare c public.relevo_config; r record;
begin
  if auth.uid() is null then raise exception 'No tienes permiso'; end if;
  select * into c from public.relevo_config;
  if c.clave is not null and coalesce(c.hasta,now())<now()+interval '12 hours' and coalesce(c.intento,'-infinity')<now()-interval '1 minute' and pg_try_advisory_xact_lock(7310) then
    begin
      perform extensions.http_set_curlopt('CURLOPT_TIMEOUT_MS','2000');
      select x.status,x.content into r from extensions.http(('POST','https://rtc.live.cloudflare.com/v1/turn/keys/'||c.clave||'/credentials/generate-ice-servers',array[extensions.http_header('Authorization','Bearer '||c.secreto)],'application/json','{"ttl":86400}')::extensions.http_request) x;
      if r.status between 200 and 299 and jsonb_typeof(r.content::jsonb->'iceServers')='array' then
        update public.relevo_config set ice=r.content::jsonb->'iceServers',hasta=now()+interval '24 hours',intento=now() returning * into c;
      else update public.relevo_config set intento=now(); end if;
    exception when others then update public.relevo_config set intento=now(); end;
  end if;
  return case when c.hasta>now()+interval '1 hour' then coalesce(c.ice,'[]') else '[]'::jsonb end;
end $$;
revoke all on function public.relevo() from public, anon; grant execute on function public.relevo() to authenticated;
select 'Respawn está al día' as resultado;
