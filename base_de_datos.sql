-- Ejecutar UNA vez en Supabase > SQL Editor
create table public.profiles(
  id uuid primary key references auth.users on delete cascade,
  username text unique not null check (username ~ '^[a-z0-9_]{3,20}$'),
  color text not null default '#7c5cff' check (color ~ '^#[0-9a-fA-F]{6}$'),
  bio text not null default '' check (char_length(bio) <= 80)
);
create table public.friendships(
  id bigint generated always as identity primary key,
  requester uuid not null references public.profiles on delete cascade,
  addressee uuid not null references public.profiles on delete cascade,
  accepted boolean not null default false,
  check (requester <> addressee)
);
create unique index friendship_pair on public.friendships(least(requester,addressee), greatest(requester,addressee));
create table public.servers(
  id uuid primary key default gen_random_uuid(),
  name text not null check (char_length(name) between 1 and 40),
  owner uuid not null references public.profiles on delete cascade,
  invite text not null unique default substr(replace(gen_random_uuid()::text,'-',''),1,10)
);
create table public.members(
  server_id uuid references public.servers on delete cascade,
  user_id uuid references public.profiles on delete cascade,
  primary key(server_id,user_id)
);
create table public.channels(
  id uuid primary key default gen_random_uuid(),
  server_id uuid references public.servers on delete cascade,
  name text not null check (char_length(name) between 1 and 30),
  dm_a uuid references public.profiles on delete cascade,
  dm_b uuid references public.profiles on delete cascade,
  unique(dm_a,dm_b),
  check ((server_id is not null and dm_a is null and dm_b is null) or (server_id is null and dm_a < dm_b))
);
create table public.messages(
  id bigint generated always as identity primary key,
  channel_id uuid not null references public.channels on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles on delete cascade,
  content text not null check (char_length(content) between 1 and 2000),
  created_at timestamptz not null default now()
);
create index on public.messages(channel_id,id desc);

create function public.on_signup() returns trigger language plpgsql security definer set search_path='' as $$
begin
  insert into public.profiles(id,username) values(new.id, lower(new.raw_user_meta_data->>'username'));
  return new;
end $$;
create trigger on_signup after insert on auth.users for each row execute function public.on_signup();

create function public.is_member(s uuid) returns boolean language sql security definer stable set search_path='' as
$$ select exists(select 1 from public.members where server_id=s and user_id=auth.uid()) $$;
create function public.can_see(c uuid) returns boolean language sql security definer stable set search_path='' as
$$ select exists(select 1 from public.channels ch where ch.id=c and
   (auth.uid() in (ch.dm_a,ch.dm_b) or public.is_member(ch.server_id))) $$;

create function public.create_server(n text) returns uuid language plpgsql security definer set search_path='' as $$
declare s uuid;
begin
  if auth.uid() is null then raise exception 'sin sesión'; end if;
  insert into public.servers(name,owner) values(n,auth.uid()) returning id into s;
  insert into public.members values(s,auth.uid());
  insert into public.channels(server_id,name) values(s,'general');
  return s;
end $$;
create function public.join_server(code text) returns uuid language plpgsql security definer set search_path='' as $$
declare s uuid;
begin
  if auth.uid() is null then raise exception 'sin sesión'; end if;
  select id into s from public.servers where invite=code;
  if s is null then raise exception 'Código no válido'; end if;
  insert into public.members values(s,auth.uid()) on conflict do nothing;
  return s;
end $$;
create function public.open_dm(friend uuid) returns uuid language plpgsql security definer set search_path='' as $$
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

create policy p1 on public.profiles for select to authenticated using (true);
create policy p2 on public.profiles for update to authenticated using (id=auth.uid()) with check (id=auth.uid());
create policy f1 on public.friendships for select to authenticated using (auth.uid() in (requester,addressee));
create policy f2 on public.friendships for insert to authenticated with check (requester=auth.uid() and not accepted);
create policy f3 on public.friendships for update to authenticated using (addressee=auth.uid()) with check (addressee=auth.uid());
create policy f4 on public.friendships for delete to authenticated using (auth.uid() in (requester,addressee));
-- el destinatario solo puede cambiar "accepted"
revoke update on public.friendships from authenticated, anon;
grant update(accepted) on public.friendships to authenticated;
create policy s1 on public.servers for select to authenticated using (public.is_member(id));
create policy m1 on public.members for select to authenticated using (public.is_member(server_id));
create policy m2 on public.members for delete to authenticated using (user_id=auth.uid());
create policy c1 on public.channels for select to authenticated using (auth.uid() in (dm_a,dm_b) or public.is_member(server_id));
create policy c2 on public.channels for insert to authenticated with check
  (dm_a is null and exists(select 1 from public.servers s where s.id=server_id and s.owner=auth.uid()));
create policy x1 on public.messages for select to authenticated using (public.can_see(channel_id));
create policy x2 on public.messages for insert to authenticated with check (user_id=auth.uid() and public.can_see(channel_id));
create policy x3 on public.messages for delete to authenticated using (user_id=auth.uid());

alter publication supabase_realtime add table public.messages, public.friendships;
