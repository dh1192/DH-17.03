"""Finding and loading plugins.

Two ways to install, same package:

- ``pip install`` into Libre Panel's Python: the package's entry points
  (``[project.entry-points."libre_panel.services"]`` and so on);
- a folder ``<settings>/plugins/<name>/`` with the package and a
  ``plugin.toml`` holding the same entry point table. That is how plugins get
  into the downloads (Windows setup, AppImage), which cannot pip install. The
  folder goes onto ``sys.path`` when one of its parts is used.

Libre Panel never downloads or installs code itself. The names of its own services and
pages (the Rust app's) are registered here too (source "built in"), so that no plugin takes
one of them.
"""

from __future__ import annotations

import importlib.util
import logging
import re
import sys
import tomllib
from collections.abc import Iterator
from dataclasses import dataclass, field
from importlib.metadata import entry_points
from pathlib import Path
from typing import Any

from libre_panel import rights
from libre_panel.config import config_dir

log = logging.getLogger(__name__)

API_VERSION = 1
PLUGINS_DIRNAME = "plugins"
PLUGIN_FILENAME = "plugin.toml"

# kind -> entry point group
GROUPS = {
    "services": "libre_panel.services",
    "screens": "libre_panel.screens",
    "widgets": "libre_panel.widgets",
    "transitions": "libre_panel.transitions",
    "toasts": "libre_panel.toasts",
    "editor_pages": "libre_panel.editor_pages",
    "sensors": "libre_panel.sensors",
    "devices": "libre_panel.devices",  # display drivers
    "themes": "libre_panel.themes",  # a package whose folder holds theme folders
}
OWN_DISTRIBUTION = "libre-panel"  # its built-in sensors and drivers are no plugins
BUILT_IN = "built in"  # the source of what Libre Panel brings itself

# Libre Panel's own parts by kind (the Rust app's: rust/app/src/plugins.rs, BUILT_IN_PARTS):
# a plugin cannot use their names.
BUILT_IN_PARTS: dict[str, tuple[str, ...]] = {
    "services": ("agents", "autopilot", "cooling", "devices", "downloads", "game", "lightring",
                 "memory", "notices", "power", "timer", "waveshare"),
    "editor_pages": ("autopilot", "control"),
    "devices": ("auto", "hongtai", "turzx", "virtual"),
}  # fmt: skip


# The kinds of field a plugin's widget type, screen or toast style declares (those of
# rust/theme/src/model.rs, whose editor forms show them): these, each with "?" for one that may
# be empty, and "enum:a|b|c".
FIELD_KINDS = frozenset({
    "int", "number", "bool", "color", "icon", "rules",
    "string", "text", "sensor", "format", "font", "asset",
})  # fmt: skip


def valid_kind(kind: Any) -> bool:
    """A field kind the loader and the editor know (plugins declare their fields with these)."""
    if not isinstance(kind, str):
        return False
    base = kind.rstrip("?")
    return base in FIELD_KINDS or (base.startswith("enum:") and len(base) > 5)


class PluginError(ValueError):
    pass


@dataclass
class Found:
    """One registered part of a plugin, loaded on first use."""

    kind: str
    name: str
    target: str  # "module:attribute"
    source: str  # where it came from, for `libre-panel plugins`
    folder: Path | None = None
    loaded: Any = None
    error: str = ""


@dataclass
class Registry:
    parts: dict[str, dict[str, Found]] = field(default_factory=dict)
    errors: list[str] = field(default_factory=list)
    # the plugin folders not loaded because Libre Panel runs with the highest rights (rights.py)
    held_back: list[str] = field(default_factory=list)

    def add(self, found: Found) -> None:
        kind = self.parts.setdefault(found.kind, {})
        if found.name in kind:
            self.errors.append(
                f"{found.kind} {found.name!r} from {found.source} ignored: "
                f"already registered by {kind[found.name].source}"
            )
            return
        kind[found.name] = found

    def names(self, kind: str) -> list[str]:
        return sorted(self.parts.get(kind, {}))

    def all(self) -> list[Found]:
        return [found for kind in sorted(self.parts) for found in self.parts[kind].values()]

    def get(self, kind: str, name: str) -> Any:
        """The plugin class (for themes: the folder), or None when it is missing or
        broken (the reason is logged)."""
        found = self.parts.get(kind, {}).get(name)
        if found is None:
            return None
        if found.loaded is None and not found.error:
            try:
                found.loaded = _load(found)
            except Exception as exc:  # a broken plugin must not stop Libre Panel
                found.error = f"{type(exc).__name__}: {exc}"
                log.error("plugin %s %r (%s) failed to load: %s", kind, name, found.source, exc)
        return found.loaded


def _base_class(kind: str) -> type:
    from libre_panel.devices.base import Display
    from libre_panel.plugins.host import Service
    from libre_panel.plugins.pages import EditorPage
    from libre_panel.plugins.render import Screen, ToastStyle, Transition, WidgetType
    from libre_panel.sensors.base import SensorProvider

    bases = {"services": Service, "screens": Screen, "widgets": WidgetType}
    drawn = {"transitions": Transition, "toasts": ToastStyle}
    sources = {"sensors": SensorProvider, "devices": Display}
    return {**bases, **drawn, "editor_pages": EditorPage, **sources}[kind]


def _theme_folder(found: Found) -> Path:
    """``themes`` parts name a package; its folder holds theme folders."""
    if ":" in found.target:
        raise PluginError(f"{found.target!r}: themes name a package, not 'module:attribute'")
    spec = importlib.util.find_spec(found.target)
    locations = list(spec.submodule_search_locations or []) if spec else []
    if not locations:
        raise PluginError(f"{found.target!r} is not a package with theme folders")
    return Path(locations[0]).resolve()


def _load(found: Found) -> Any:
    if found.folder is not None and str(found.folder) not in sys.path:
        sys.path.insert(0, str(found.folder))
    if found.kind == "themes":
        return _theme_folder(found)
    module_name, _, attribute = found.target.partition(":")
    if not module_name or not attribute:
        raise PluginError(f"{found.target!r} is not 'module:attribute'")
    module = __import__(module_name, fromlist=[attribute])
    obj = getattr(module, attribute)
    base = _base_class(found.kind)
    if not (isinstance(obj, type) and issubclass(obj, base)):
        raise PluginError(f"{found.target} is not a {base.__name__}")
    api = getattr(obj, "api", None)
    if api != API_VERSION:
        raise PluginError(
            f"{found.target} is written for plugin API {api}; "
            f"this Libre Panel has API {API_VERSION}"
        )
    fields = {"widgets": "spec", "screens": "options", "toasts": "options"}.get(found.kind)
    if fields:
        for key, declared in getattr(obj, fields).items():
            if not (isinstance(declared, tuple) and len(declared) == 2 and valid_kind(declared[0])):
                raise PluginError(f"{found.target}.{fields}[{key!r}]: unknown field kind")
    if found.kind == "widgets" and "." not in found.name:
        raise PluginError(
            f"widget type {found.name!r} needs a dot (e.g. 'myplugin.ring'), "
            "so it never clashes with a built-in widget"
        )
    return obj


def plugins_dir() -> Path:
    return config_dir() / PLUGINS_DIRNAME


def discover(folder: Path | None = None) -> Registry:
    """Everything installed, without importing any plugin code yet."""
    registry = Registry()
    for kind, names in BUILT_IN_PARTS.items():
        for name in names:
            registry.add(Found(kind, name, "", BUILT_IN))  # (nothing to load: the app's own)
    for kind, group in GROUPS.items():
        for entry in _installed(group):
            dist = entry.dist
            source = f"package {dist.name} {dist.version}" if dist else "package"
            registry.add(Found(kind, entry.name, entry.value, source))
    root = rights.judged(folder or plugins_dir())
    if root.is_dir():
        plugins = sorted(p for p in root.iterdir() if (p / PLUGIN_FILENAME).is_file())
        if plugins and not rights.safe_place(root):
            # with the highest rights, code that programs without them may change: never
            registry.held_back = [plugin.name for plugin in plugins]
            log.warning("plugins: Libre Panel runs with the highest rights and loads no plugin "
                        "folder from %s, where others may change them: %s", root,
                        ", ".join(registry.held_back))  # fmt: skip
            plugins = []
        for plugin in plugins:
            _read_folder(plugin, registry)
    for error in registry.errors:
        log.error("plugins: %s", error)
    return registry


def _installed(group: str) -> Iterator[Any]:
    """Entry points of installed packages, Libre Panel's own aside."""
    for entry in entry_points(group=group):
        dist = entry.dist
        if dist is not None and re.sub(r"[-_.]+", "-", dist.name).lower() == OWN_DISTRIBUTION:
            continue
        yield entry


def _read_folder(folder: Path, registry: Registry) -> None:
    source = f"folder {folder}"
    try:
        meta = tomllib.loads((folder / PLUGIN_FILENAME).read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        registry.errors.append(f"{source}: {PLUGIN_FILENAME} unreadable ({exc})")
        return
    if meta.get("api") != API_VERSION:
        registry.errors.append(
            f"{source}: written for plugin API {meta.get('api')}; "
            f"this Libre Panel has API {API_VERSION}"
        )
        return
    table = meta.get("entry-points", {})
    kinds = {group: kind for kind, group in GROUPS.items()}
    for group, parts in table.items() if isinstance(table, dict) else []:
        if group not in kinds:
            registry.errors.append(f"{source}: unknown entry point group {group!r}")
            continue
        for name, target in parts.items() if isinstance(parts, dict) else []:
            if isinstance(target, str):
                registry.add(Found(kinds[group], name, target, source, folder=folder))


_registry: Registry | None = None


def registry() -> Registry:
    """The installed plugins (found once per process)."""
    global _registry
    if _registry is None:
        _registry = discover()
    return _registry


def reset_registry() -> None:
    """Look again (tests, and after installing a plugin folder)."""
    global _registry
    _registry = None
