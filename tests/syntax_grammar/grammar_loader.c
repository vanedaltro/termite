/* A host native Lua module that loads a grammar module and returns its parser
 * entry point as light userdata. The grammar module is never unloaded. */
#include <dlfcn.h>
#include <lauxlib.h>
#include <lua.h>

static int open_entry(lua_State *lua) {
    const char *path = luaL_checkstring(lua, 1);
    const char *symbol = luaL_checkstring(lua, 2);
    void *module = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    void *entry = module ? dlsym(module, symbol) : NULL;
    if (!entry) return luaL_error(lua, "%s", dlerror());
    lua_pushlightuserdata(lua, entry);
    return 1;
}

int luaopen_termite_grammar_loader(lua_State *lua) {
    const luaL_Reg functions[] = {{"open", open_entry}, {NULL, NULL}};
    luaL_newlib(lua, functions);
    return 1;
}
