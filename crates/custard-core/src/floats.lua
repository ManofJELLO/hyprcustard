if hyprcustard_floats then hyprcustard_floats.stop() end
-- A window switched from tiled to floating gets a size to work with, wholly
-- on screen with its title bar, and keeps the size it is given.
do
    -- What is known of each window, and the size last chosen for each app.
    -- Kept in a file while the config is read again, which starts Lua afresh.
    local windows, apps, subs = {}, {}, {}
    local dir, instance = os.getenv("XDG_RUNTIME_DIR"), os.getenv("HYPRLAND_INSTANCE_SIGNATURE")
    local file = dir and instance and dir .. "/hypr/" .. instance .. "/hyprcustard-floats"
    local SIZES, FLAGS = { "opened", "last", "chosen", "default", "normal" }, { "switched", "waiting" }

    local function of(id)
        windows[id] = windows[id] or {}
        return windows[id]
    end
    local function load_state()
        local f = file and io.open(file)
        if not f then return end
        for line in f:lines() do
            local what, x, y, whose = line:match("^(%w+) (%d+) (%d+) (.*)$")
            local size = what and { x = tonumber(x), y = tonumber(y) }
            if what == "app" then
                apps[whose] = size
            elseif what then
                of(whose)[what] = size.x > 0 and size or true
            end
        end
        f:close()
    end
    local function save_state()
        local f = file and io.open(file, "w")
        if not f then return end
        for class, s in pairs(apps) do f:write(("app %d %d %s\n"):format(s.x, s.y, class)) end
        for id, r in pairs(windows) do
            for _, k in ipairs(SIZES) do
                if r[k] then f:write(("%s %d %d %s\n"):format(k, r[k].x, r[k].y, id)) end
            end
            for _, k in ipairs(FLAGS) do
                if r[k] then f:write(("%s 0 0 %s\n"):format(k, id)) end
            end
        end
        f:close()
    end

    local function near(a, b, by)
        return a and b and math.abs(a.x - b.x) <= by and math.abs(a.y - b.y) <= by
    end
    local function middle(box)
        return { x = box.at.x + box.size.x / 2, y = box.at.y + box.size.y / 2 }
    end
    local function option(key) return hl.get_config(key) or 0 end

    -- Where a window fits: clear of bars and docks, below its title bar and
    -- its group's tabs.
    local function room(w)
        local m = w.monitor
        if not m then return nil end
        local wide, high = m.width / m.scale, m.height / m.scale
        if m.transform % 2 == 1 then wide, high = high, wide end
        local top = 0
        for _, name in ipairs({ "custardbars", "hyprbars" }) do
            local key = "plugin." .. name
            if hl.plugin and hl.plugin[name] and hl.get_config(key .. ".enabled") ~= false then
                top = math.max(top, option(key .. ".bar_height"))
            end
        end
        if w.group and hl.get_config("group.groupbar.enabled") then
            local key = "group.groupbar."
            local gap = option(key .. "gaps_out")
            local tab = gap + option(key .. "indicator_height") + option(key .. "indicator_gap")
            if hl.get_config(key .. "render_titles") or hl.get_config(key .. "gradients") then
                tab = tab + option(key .. "height")
            end
            if hl.get_config(key .. "stacked") then tab = tab * w.group.size end
            top = top + tab + (hl.get_config(key .. "keep_upper_gap") and gap or 0)
        end
        local r, edge = m.reserved, option("general.border_size")
        return {
            at = { x = m.x + r.left + edge, y = m.y + r.top + edge + top },
            size = {
                x = wide - r.left - r.right - 2 * edge,
                y = high - r.top - r.bottom - 2 * edge - top,
            },
        }
    end

    -- Put a window of this size as near `center` as it fits.
    local function put(w, size, center, all)
        local function along(axis)
            local last = all.at[axis] + all.size[axis] - size[axis]
            return math.floor(math.max(all.at[axis], math.min(center[axis] - size[axis] / 2, last)))
        end
        local window = "address:" .. w.address
        if not near(w.size, size, 0) then
            hl.dispatch(hl.dsp.window.resize({ x = size.x, y = size.y, window = window }))
        end
        hl.dispatch(hl.dsp.window.move({ x = along("x"), y = along("y"), window = window }))
    end

    local function settle(w, r)
        local all, tile, size, center = room(w), r.tile, w.size, middle(w)
        if not all or not tile then return end
        local home = middle(tile)
        local in_place = near(center, home, 32)
        local pointer = hl.get_cursor_pos()
        local by_middle = hl.get_config("binds.drag_center_window") ~= false
        -- Being dragged out of the tiles, held by its middle.
        if by_middle and not near(center, home, 16) and near(center, pointer, 3) then
            r.dragged = true
            return
        end
        -- The size Hyprland gives by itself: the one the window opened with,
        -- or last had floating. Any other was set along with the floating,
        -- as a key can do, and stays.
        local chosen = r.chosen or apps[w.initial_class]
        local fits = size.x <= all.size.x and size.y <= all.size.y
        if near(size, tile.size, 40) or near(size, r.opened, 40) or near(size, r.last, 12)
            or (in_place and (chosen or not fits)) then
            -- Held where it was grabbed, a dragged window looks the same as
            -- one switched in place: this keeps it under the pointer.
            local share = { x = 0.5, y = 0.5 }
            if not by_middle and pointer and near(size, tile.size, 40) then
                local x = (pointer.x - tile.at.x) / tile.size.x
                local y = (pointer.y - tile.at.y) / tile.size.y
                if x >= 0 and x <= 1 and y >= 0 and y <= 1 then
                    share, center = { x = x, y = y }, pointer
                end
            end
            size = chosen
            if not size then
                size = { x = math.floor(tile.size.x * 0.85), y = math.floor(tile.size.y * 0.85) }
                r.default = size
            end
            size = { x = math.min(size.x, all.size.x), y = math.min(size.y, all.size.y) }
            center = {
                x = center.x + (0.5 - share.x) * size.x,
                y = center.y + (0.5 - share.y) * size.y,
            }
        elseif not in_place then
            return
        end
        put(w, size, center, all)

        -- An app with a least size grows to it once it has drawn, around its
        -- middle, which can push it off the screen again.
        local asked, at = size, middle(w)
        hl.timer(function()
            if not w.stable_id or not w.floating or w.fullscreen ~= 0 then return end
            if near(w.size, asked, 1) or not near(middle(w), at, 2) then return end
            if near(r.default, asked, 1) then r.default = w.size end
            local now = room(w)
            if now then put(w, w.size, at, now) end
        end, { timeout = 250, type = "oneshot" })
    end

    -- Note the size a window has as it stops floating, or closes.
    local function note(w, r)
        local size = w.fullscreen == 0 and not r.full and w.size or r.normal
        if size and not r.dragged and not r.waiting then
            r.last = size
            if not near(size, r.default, 4) then
                r.chosen = size
                if r.switched then apps[w.initial_class] = size end
            end
        end
    end

    local function on(event, fn)
        subs[#subs + 1] = hl.on(event, function(w, more)
            local id = w and w.stable_id
            if id then fn(w, of(id), more, id) end
        end)
    end
    on("window.open", function(w, r)
        r.floating = w.floating
        if not w.floating then r.opened = w.size end
    end)
    -- Comes as a window is set floating, tiled or fullscreen, before it
    -- changes size.
    on("window.update_rules", function(w, r)
        if w.floating then
            r.tile = r.tile or { at = w.at, size = w.size }
            if r.floating and not r.full then r.normal = w.size end
            r.full = w.fullscreen ~= 0
        elseif r.tile then
            note(w, r)
            r.tile, r.normal, r.default, r.full = nil, nil, nil, nil
            r.dragged, r.waiting, r.switched, r.floating = nil, nil, nil, nil
        end
    end)
    on("window.update_state", function(w, r, changed)
        if not changed.float or r.floating then return end
        r.floating = true
        -- Put into a group that floats already, it takes the group's size.
        for _, other in ipairs(w.group and w.group.members or {}) do
            if other.stable_id ~= w.stable_id and of(other.stable_id).floating then return end
        end
        r.switched = true
        if w.fullscreen == 0 then settle(w, r) else r.waiting = true end
    end)
    on("window.fullscreen", function(w, r)
        if not r.waiting or w.fullscreen ~= 0 then return end
        hl.timer(function()
            if not r.waiting or not w.stable_id or w.fullscreen ~= 0 then return end
            r.waiting = nil
            if w.floating then settle(w, r) end
        end, { timeout = 1, type = "oneshot" })
    end)
    on("window.close", function(w, r, _, id)
        if w.floating and r.switched then note(w, r) end
        windows[id] = nil
    end)
    subs[#subs + 1] = hl.on("config.unload", save_state)

    load_state()
    local open = {}
    for _, w in ipairs(hl.get_windows()) do
        open[w.stable_id] = true
        local r = of(w.stable_id)
        r.floating, r.full = w.floating or nil, w.fullscreen ~= 0
    end
    for id in pairs(windows) do
        if not open[id] then windows[id] = nil end
    end
    hyprcustard_floats = {
        stop = function()
            save_state()
            for _, sub in ipairs(subs) do sub:remove() end
            hyprcustard_floats = nil
        end,
    }
end
