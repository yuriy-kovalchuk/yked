#include "tree_sitter/parser.h"

#if defined(__GNUC__) || defined(__clang__)
#pragma GCC diagnostic ignored "-Wmissing-field-initializers"
#endif

#define LANGUAGE_VERSION 14
#define STATE_COUNT 386
#define LARGE_STATE_COUNT 2
#define SYMBOL_COUNT 120
#define ALIAS_COUNT 0
#define TOKEN_COUNT 64
#define EXTERNAL_TOKEN_COUNT 3
#define FIELD_COUNT 13
#define MAX_ALIAS_SEQUENCE_LENGTH 8
#define PRODUCTION_ID_COUNT 17

enum ts_symbol_identifiers {
  sym__ident = 1,
  sym_comment = 2,
  sym_null = 3,
  sym_true = 4,
  sym_false = 5,
  sym_self = 6,
  sym_dollar = 7,
  sym_super = 8,
  sym_local = 9,
  sym_tailstrict = 10,
  anon_sym_LBRACE = 11,
  anon_sym_RBRACE = 12,
  anon_sym_LBRACK = 13,
  anon_sym_COMMA = 14,
  anon_sym_RBRACK = 15,
  anon_sym_DOT = 16,
  anon_sym_COLON = 17,
  anon_sym_LPAREN = 18,
  anon_sym_RPAREN = 19,
  anon_sym_SEMI = 20,
  anon_sym_if = 21,
  anon_sym_then = 22,
  anon_sym_else = 23,
  anon_sym_STAR = 24,
  anon_sym_SLASH = 25,
  anon_sym_PERCENT = 26,
  anon_sym_PLUS = 27,
  anon_sym_DASH = 28,
  anon_sym_LT_LT = 29,
  anon_sym_GT_GT = 30,
  anon_sym_LT = 31,
  anon_sym_LT_EQ = 32,
  anon_sym_GT = 33,
  anon_sym_GT_EQ = 34,
  anon_sym_in = 35,
  anon_sym_EQ_EQ = 36,
  anon_sym_BANG_EQ = 37,
  sym_bitand = 38,
  sym_bitxor = 39,
  sym_bitor = 40,
  sym_and = 41,
  sym_or = 42,
  anon_sym_BANG = 43,
  anon_sym_TILDE = 44,
  anon_sym_function = 45,
  anon_sym_import = 46,
  anon_sym_importstr = 47,
  anon_sym_error = 48,
  anon_sym_COLON_COLON = 49,
  anon_sym_COLON_COLON_COLON = 50,
  anon_sym_for = 51,
  anon_sym_assert = 52,
  anon_sym_EQ = 53,
  sym__number = 54,
  anon_sym_AT = 55,
  sym__single = 56,
  sym__double = 57,
  aux_sym__str_double_token1 = 58,
  aux_sym__str_single_token1 = 59,
  sym_escape_sequence = 60,
  sym__string_start = 61,
  sym__string_content = 62,
  sym__string_end = 63,
  sym_document = 64,
  sym__expr = 65,
  sym_number = 66,
  sym_string = 67,
  sym_object = 68,
  sym_array = 69,
  sym_forloop = 70,
  sym_fieldaccess = 71,
  sym_indexing = 72,
  sym_fieldaccess_super = 73,
  sym_indexing_super = 74,
  sym_functioncall = 75,
  sym_id = 76,
  sym_local_bind = 77,
  sym_conditional = 78,
  sym_multiplicative = 79,
  sym_additive = 80,
  sym_bitshift = 81,
  sym_comparison = 82,
  sym_equality = 83,
  sym_binary = 84,
  sym_unary = 85,
  sym_unaryop = 86,
  sym_implicit_plus = 87,
  sym_anonymous_function = 88,
  sym__assert_expr = 89,
  sym_import = 90,
  sym_importstr = 91,
  sym_error = 92,
  sym_in_super = 93,
  sym_parenthesis = 94,
  sym_objforloop = 95,
  sym_member = 96,
  sym_field = 97,
  sym_objlocal = 98,
  sym_compspec = 99,
  sym_forspec = 100,
  sym_ifspec = 101,
  sym_fieldname = 102,
  sym_assert = 103,
  sym_bind = 104,
  sym_args = 105,
  sym_named_argument = 106,
  sym_params = 107,
  sym_param = 108,
  sym__string = 109,
  aux_sym__str_double = 110,
  aux_sym__str_single = 111,
  aux_sym_array_repeat1 = 112,
  aux_sym_local_bind_repeat1 = 113,
  aux_sym_objinside_repeat1 = 114,
  aux_sym_objforloop_repeat1 = 115,
  aux_sym_objforloop_repeat2 = 116,
  aux_sym_compspec_repeat1 = 117,
  aux_sym_args_repeat1 = 118,
  aux_sym_params_repeat1 = 119,
};

static const char * const ts_symbol_names[] = {
  [ts_builtin_sym_end] = "end",
  [sym__ident] = "_ident",
  [sym_comment] = "comment",
  [sym_null] = "null",
  [sym_true] = "true",
  [sym_false] = "false",
  [sym_self] = "self",
  [sym_dollar] = "dollar",
  [sym_super] = "super",
  [sym_local] = "local",
  [sym_tailstrict] = "tailstrict",
  [anon_sym_LBRACE] = "{",
  [anon_sym_RBRACE] = "}",
  [anon_sym_LBRACK] = "[",
  [anon_sym_COMMA] = ",",
  [anon_sym_RBRACK] = "]",
  [anon_sym_DOT] = ".",
  [anon_sym_COLON] = ":",
  [anon_sym_LPAREN] = "(",
  [anon_sym_RPAREN] = ")",
  [anon_sym_SEMI] = ";",
  [anon_sym_if] = "if",
  [anon_sym_then] = "then",
  [anon_sym_else] = "else",
  [anon_sym_STAR] = "*",
  [anon_sym_SLASH] = "/",
  [anon_sym_PERCENT] = "%",
  [anon_sym_PLUS] = "+",
  [anon_sym_DASH] = "-",
  [anon_sym_LT_LT] = "<<",
  [anon_sym_GT_GT] = ">>",
  [anon_sym_LT] = "<",
  [anon_sym_LT_EQ] = "<=",
  [anon_sym_GT] = ">",
  [anon_sym_GT_EQ] = ">=",
  [anon_sym_in] = "in",
  [anon_sym_EQ_EQ] = "==",
  [anon_sym_BANG_EQ] = "!=",
  [sym_bitand] = "bitand",
  [sym_bitxor] = "bitxor",
  [sym_bitor] = "bitor",
  [sym_and] = "and",
  [sym_or] = "or",
  [anon_sym_BANG] = "!",
  [anon_sym_TILDE] = "~",
  [anon_sym_function] = "function",
  [anon_sym_import] = "import",
  [anon_sym_importstr] = "importstr",
  [anon_sym_error] = "error",
  [anon_sym_COLON_COLON] = "::",
  [anon_sym_COLON_COLON_COLON] = ":::",
  [anon_sym_for] = "for",
  [anon_sym_assert] = "assert",
  [anon_sym_EQ] = "=",
  [sym__number] = "_number",
  [anon_sym_AT] = "@",
  [sym__single] = "string_start",
  [sym__double] = "string_start",
  [aux_sym__str_double_token1] = "_str_double_token1",
  [aux_sym__str_single_token1] = "_str_single_token1",
  [sym_escape_sequence] = "escape_sequence",
  [sym__string_start] = "string_start",
  [sym__string_content] = "string_content",
  [sym__string_end] = "string_end",
  [sym_document] = "document",
  [sym__expr] = "_expr",
  [sym_number] = "number",
  [sym_string] = "string",
  [sym_object] = "object",
  [sym_array] = "array",
  [sym_forloop] = "forloop",
  [sym_fieldaccess] = "fieldaccess",
  [sym_indexing] = "indexing",
  [sym_fieldaccess_super] = "fieldaccess_super",
  [sym_indexing_super] = "indexing_super",
  [sym_functioncall] = "functioncall",
  [sym_id] = "id",
  [sym_local_bind] = "local_bind",
  [sym_conditional] = "conditional",
  [sym_multiplicative] = "multiplicative",
  [sym_additive] = "additive",
  [sym_bitshift] = "bitshift",
  [sym_comparison] = "comparison",
  [sym_equality] = "equality",
  [sym_binary] = "binary",
  [sym_unary] = "unary",
  [sym_unaryop] = "unaryop",
  [sym_implicit_plus] = "implicit_plus",
  [sym_anonymous_function] = "anonymous_function",
  [sym__assert_expr] = "_assert_expr",
  [sym_import] = "import",
  [sym_importstr] = "importstr",
  [sym_error] = "error",
  [sym_in_super] = "in_super",
  [sym_parenthesis] = "parenthesis",
  [sym_objforloop] = "objforloop",
  [sym_member] = "member",
  [sym_field] = "field",
  [sym_objlocal] = "objlocal",
  [sym_compspec] = "compspec",
  [sym_forspec] = "forspec",
  [sym_ifspec] = "ifspec",
  [sym_fieldname] = "fieldname",
  [sym_assert] = "assert",
  [sym_bind] = "bind",
  [sym_args] = "args",
  [sym_named_argument] = "named_argument",
  [sym_params] = "params",
  [sym_param] = "param",
  [sym__string] = "_string",
  [aux_sym__str_double] = "_str_double",
  [aux_sym__str_single] = "_str_single",
  [aux_sym_array_repeat1] = "array_repeat1",
  [aux_sym_local_bind_repeat1] = "local_bind_repeat1",
  [aux_sym_objinside_repeat1] = "objinside_repeat1",
  [aux_sym_objforloop_repeat1] = "objforloop_repeat1",
  [aux_sym_objforloop_repeat2] = "objforloop_repeat2",
  [aux_sym_compspec_repeat1] = "compspec_repeat1",
  [aux_sym_args_repeat1] = "args_repeat1",
  [aux_sym_params_repeat1] = "params_repeat1",
};

static const TSSymbol ts_symbol_map[] = {
  [ts_builtin_sym_end] = ts_builtin_sym_end,
  [sym__ident] = sym__ident,
  [sym_comment] = sym_comment,
  [sym_null] = sym_null,
  [sym_true] = sym_true,
  [sym_false] = sym_false,
  [sym_self] = sym_self,
  [sym_dollar] = sym_dollar,
  [sym_super] = sym_super,
  [sym_local] = sym_local,
  [sym_tailstrict] = sym_tailstrict,
  [anon_sym_LBRACE] = anon_sym_LBRACE,
  [anon_sym_RBRACE] = anon_sym_RBRACE,
  [anon_sym_LBRACK] = anon_sym_LBRACK,
  [anon_sym_COMMA] = anon_sym_COMMA,
  [anon_sym_RBRACK] = anon_sym_RBRACK,
  [anon_sym_DOT] = anon_sym_DOT,
  [anon_sym_COLON] = anon_sym_COLON,
  [anon_sym_LPAREN] = anon_sym_LPAREN,
  [anon_sym_RPAREN] = anon_sym_RPAREN,
  [anon_sym_SEMI] = anon_sym_SEMI,
  [anon_sym_if] = anon_sym_if,
  [anon_sym_then] = anon_sym_then,
  [anon_sym_else] = anon_sym_else,
  [anon_sym_STAR] = anon_sym_STAR,
  [anon_sym_SLASH] = anon_sym_SLASH,
  [anon_sym_PERCENT] = anon_sym_PERCENT,
  [anon_sym_PLUS] = anon_sym_PLUS,
  [anon_sym_DASH] = anon_sym_DASH,
  [anon_sym_LT_LT] = anon_sym_LT_LT,
  [anon_sym_GT_GT] = anon_sym_GT_GT,
  [anon_sym_LT] = anon_sym_LT,
  [anon_sym_LT_EQ] = anon_sym_LT_EQ,
  [anon_sym_GT] = anon_sym_GT,
  [anon_sym_GT_EQ] = anon_sym_GT_EQ,
  [anon_sym_in] = anon_sym_in,
  [anon_sym_EQ_EQ] = anon_sym_EQ_EQ,
  [anon_sym_BANG_EQ] = anon_sym_BANG_EQ,
  [sym_bitand] = sym_bitand,
  [sym_bitxor] = sym_bitxor,
  [sym_bitor] = sym_bitor,
  [sym_and] = sym_and,
  [sym_or] = sym_or,
  [anon_sym_BANG] = anon_sym_BANG,
  [anon_sym_TILDE] = anon_sym_TILDE,
  [anon_sym_function] = anon_sym_function,
  [anon_sym_import] = anon_sym_import,
  [anon_sym_importstr] = anon_sym_importstr,
  [anon_sym_error] = anon_sym_error,
  [anon_sym_COLON_COLON] = anon_sym_COLON_COLON,
  [anon_sym_COLON_COLON_COLON] = anon_sym_COLON_COLON_COLON,
  [anon_sym_for] = anon_sym_for,
  [anon_sym_assert] = anon_sym_assert,
  [anon_sym_EQ] = anon_sym_EQ,
  [sym__number] = sym__number,
  [anon_sym_AT] = anon_sym_AT,
  [sym__single] = sym__string_start,
  [sym__double] = sym__string_start,
  [aux_sym__str_double_token1] = aux_sym__str_double_token1,
  [aux_sym__str_single_token1] = aux_sym__str_single_token1,
  [sym_escape_sequence] = sym_escape_sequence,
  [sym__string_start] = sym__string_start,
  [sym__string_content] = sym__string_content,
  [sym__string_end] = sym__string_end,
  [sym_document] = sym_document,
  [sym__expr] = sym__expr,
  [sym_number] = sym_number,
  [sym_string] = sym_string,
  [sym_object] = sym_object,
  [sym_array] = sym_array,
  [sym_forloop] = sym_forloop,
  [sym_fieldaccess] = sym_fieldaccess,
  [sym_indexing] = sym_indexing,
  [sym_fieldaccess_super] = sym_fieldaccess_super,
  [sym_indexing_super] = sym_indexing_super,
  [sym_functioncall] = sym_functioncall,
  [sym_id] = sym_id,
  [sym_local_bind] = sym_local_bind,
  [sym_conditional] = sym_conditional,
  [sym_multiplicative] = sym_multiplicative,
  [sym_additive] = sym_additive,
  [sym_bitshift] = sym_bitshift,
  [sym_comparison] = sym_comparison,
  [sym_equality] = sym_equality,
  [sym_binary] = sym_binary,
  [sym_unary] = sym_unary,
  [sym_unaryop] = sym_unaryop,
  [sym_implicit_plus] = sym_implicit_plus,
  [sym_anonymous_function] = sym_anonymous_function,
  [sym__assert_expr] = sym__assert_expr,
  [sym_import] = sym_import,
  [sym_importstr] = sym_importstr,
  [sym_error] = sym_error,
  [sym_in_super] = sym_in_super,
  [sym_parenthesis] = sym_parenthesis,
  [sym_objforloop] = sym_objforloop,
  [sym_member] = sym_member,
  [sym_field] = sym_field,
  [sym_objlocal] = sym_objlocal,
  [sym_compspec] = sym_compspec,
  [sym_forspec] = sym_forspec,
  [sym_ifspec] = sym_ifspec,
  [sym_fieldname] = sym_fieldname,
  [sym_assert] = sym_assert,
  [sym_bind] = sym_bind,
  [sym_args] = sym_args,
  [sym_named_argument] = sym_named_argument,
  [sym_params] = sym_params,
  [sym_param] = sym_param,
  [sym__string] = sym__string,
  [aux_sym__str_double] = aux_sym__str_double,
  [aux_sym__str_single] = aux_sym__str_single,
  [aux_sym_array_repeat1] = aux_sym_array_repeat1,
  [aux_sym_local_bind_repeat1] = aux_sym_local_bind_repeat1,
  [aux_sym_objinside_repeat1] = aux_sym_objinside_repeat1,
  [aux_sym_objforloop_repeat1] = aux_sym_objforloop_repeat1,
  [aux_sym_objforloop_repeat2] = aux_sym_objforloop_repeat2,
  [aux_sym_compspec_repeat1] = aux_sym_compspec_repeat1,
  [aux_sym_args_repeat1] = aux_sym_args_repeat1,
  [aux_sym_params_repeat1] = aux_sym_params_repeat1,
};

static const TSSymbolMetadata ts_symbol_metadata[] = {
  [ts_builtin_sym_end] = {
    .visible = false,
    .named = true,
  },
  [sym__ident] = {
    .visible = false,
    .named = true,
  },
  [sym_comment] = {
    .visible = true,
    .named = true,
  },
  [sym_null] = {
    .visible = true,
    .named = true,
  },
  [sym_true] = {
    .visible = true,
    .named = true,
  },
  [sym_false] = {
    .visible = true,
    .named = true,
  },
  [sym_self] = {
    .visible = true,
    .named = true,
  },
  [sym_dollar] = {
    .visible = true,
    .named = true,
  },
  [sym_super] = {
    .visible = true,
    .named = true,
  },
  [sym_local] = {
    .visible = true,
    .named = true,
  },
  [sym_tailstrict] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_LBRACE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RBRACE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LBRACK] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COMMA] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RBRACK] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DOT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COLON] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LPAREN] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RPAREN] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_SEMI] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_if] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_then] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_else] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_STAR] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_SLASH] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PERCENT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PLUS] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DASH] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LT_LT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_GT_GT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LT_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_GT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_GT_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_in] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_EQ_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_BANG_EQ] = {
    .visible = true,
    .named = false,
  },
  [sym_bitand] = {
    .visible = true,
    .named = true,
  },
  [sym_bitxor] = {
    .visible = true,
    .named = true,
  },
  [sym_bitor] = {
    .visible = true,
    .named = true,
  },
  [sym_and] = {
    .visible = true,
    .named = true,
  },
  [sym_or] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_BANG] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_TILDE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_function] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_import] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_importstr] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_error] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COLON_COLON] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COLON_COLON_COLON] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_for] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_assert] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_EQ] = {
    .visible = true,
    .named = false,
  },
  [sym__number] = {
    .visible = false,
    .named = true,
  },
  [anon_sym_AT] = {
    .visible = true,
    .named = false,
  },
  [sym__single] = {
    .visible = true,
    .named = true,
  },
  [sym__double] = {
    .visible = true,
    .named = true,
  },
  [aux_sym__str_double_token1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__str_single_token1] = {
    .visible = false,
    .named = false,
  },
  [sym_escape_sequence] = {
    .visible = true,
    .named = true,
  },
  [sym__string_start] = {
    .visible = true,
    .named = true,
  },
  [sym__string_content] = {
    .visible = true,
    .named = true,
  },
  [sym__string_end] = {
    .visible = true,
    .named = true,
  },
  [sym_document] = {
    .visible = true,
    .named = true,
  },
  [sym__expr] = {
    .visible = false,
    .named = true,
  },
  [sym_number] = {
    .visible = true,
    .named = true,
  },
  [sym_string] = {
    .visible = true,
    .named = true,
  },
  [sym_object] = {
    .visible = true,
    .named = true,
  },
  [sym_array] = {
    .visible = true,
    .named = true,
  },
  [sym_forloop] = {
    .visible = true,
    .named = true,
  },
  [sym_fieldaccess] = {
    .visible = true,
    .named = true,
  },
  [sym_indexing] = {
    .visible = true,
    .named = true,
  },
  [sym_fieldaccess_super] = {
    .visible = true,
    .named = true,
  },
  [sym_indexing_super] = {
    .visible = true,
    .named = true,
  },
  [sym_functioncall] = {
    .visible = true,
    .named = true,
  },
  [sym_id] = {
    .visible = true,
    .named = true,
  },
  [sym_local_bind] = {
    .visible = true,
    .named = true,
  },
  [sym_conditional] = {
    .visible = true,
    .named = true,
  },
  [sym_multiplicative] = {
    .visible = true,
    .named = true,
  },
  [sym_additive] = {
    .visible = true,
    .named = true,
  },
  [sym_bitshift] = {
    .visible = true,
    .named = true,
  },
  [sym_comparison] = {
    .visible = true,
    .named = true,
  },
  [sym_equality] = {
    .visible = true,
    .named = true,
  },
  [sym_binary] = {
    .visible = true,
    .named = true,
  },
  [sym_unary] = {
    .visible = true,
    .named = true,
  },
  [sym_unaryop] = {
    .visible = true,
    .named = true,
  },
  [sym_implicit_plus] = {
    .visible = true,
    .named = true,
  },
  [sym_anonymous_function] = {
    .visible = true,
    .named = true,
  },
  [sym__assert_expr] = {
    .visible = false,
    .named = true,
  },
  [sym_import] = {
    .visible = true,
    .named = true,
  },
  [sym_importstr] = {
    .visible = true,
    .named = true,
  },
  [sym_error] = {
    .visible = true,
    .named = true,
  },
  [sym_in_super] = {
    .visible = true,
    .named = true,
  },
  [sym_parenthesis] = {
    .visible = true,
    .named = true,
  },
  [sym_objforloop] = {
    .visible = true,
    .named = true,
  },
  [sym_member] = {
    .visible = true,
    .named = true,
  },
  [sym_field] = {
    .visible = true,
    .named = true,
  },
  [sym_objlocal] = {
    .visible = true,
    .named = true,
  },
  [sym_compspec] = {
    .visible = true,
    .named = true,
  },
  [sym_forspec] = {
    .visible = true,
    .named = true,
  },
  [sym_ifspec] = {
    .visible = true,
    .named = true,
  },
  [sym_fieldname] = {
    .visible = true,
    .named = true,
  },
  [sym_assert] = {
    .visible = true,
    .named = true,
  },
  [sym_bind] = {
    .visible = true,
    .named = true,
  },
  [sym_args] = {
    .visible = true,
    .named = true,
  },
  [sym_named_argument] = {
    .visible = true,
    .named = true,
  },
  [sym_params] = {
    .visible = true,
    .named = true,
  },
  [sym_param] = {
    .visible = true,
    .named = true,
  },
  [sym__string] = {
    .visible = false,
    .named = true,
  },
  [aux_sym__str_double] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__str_single] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_array_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_local_bind_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_objinside_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_objforloop_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_objforloop_repeat2] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_compspec_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_args_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_params_repeat1] = {
    .visible = false,
    .named = false,
  },
};

enum ts_field_identifiers {
  field_alternative = 1,
  field_argument = 2,
  field_body = 3,
  field_condition = 4,
  field_consequence = 5,
  field_function = 6,
  field_identifier = 7,
  field_last = 8,
  field_left = 9,
  field_operator = 10,
  field_params = 11,
  field_right = 12,
  field_value = 13,
};

static const char * const ts_field_names[] = {
  [0] = NULL,
  [field_alternative] = "alternative",
  [field_argument] = "argument",
  [field_body] = "body",
  [field_condition] = "condition",
  [field_consequence] = "consequence",
  [field_function] = "function",
  [field_identifier] = "identifier",
  [field_last] = "last",
  [field_left] = "left",
  [field_operator] = "operator",
  [field_params] = "params",
  [field_right] = "right",
  [field_value] = "value",
};

static const TSFieldMapSlice ts_field_map_slices[PRODUCTION_ID_COUNT] = {
  [2] = {.index = 0, .length = 2},
  [4] = {.index = 2, .length = 1},
  [6] = {.index = 3, .length = 1},
  [7] = {.index = 4, .length = 3},
  [8] = {.index = 7, .length = 2},
  [9] = {.index = 9, .length = 1},
  [11] = {.index = 10, .length = 2},
  [12] = {.index = 12, .length = 2},
  [13] = {.index = 14, .length = 2},
  [14] = {.index = 16, .length = 1},
  [15] = {.index = 17, .length = 3},
  [16] = {.index = 20, .length = 3},
};

static const TSFieldMapEntry ts_field_map_entries[] = {
  [0] =
    {field_argument, 1},
    {field_operator, 0},
  [2] =
    {field_identifier, 0},
  [3] =
    {field_last, 2},
  [4] =
    {field_left, 0},
    {field_operator, 1},
    {field_right, 2},
  [7] =
    {field_condition, 1},
    {field_consequence, 3},
  [9] =
    {field_body, 3},
  [10] =
    {field_identifier, 0},
    {field_value, 2},
  [12] =
    {field_body, 4},
    {field_params, 2},
  [14] =
    {field_body, 4},
    {field_function, 0},
  [16] =
    {field_function, 0},
  [17] =
    {field_alternative, 5},
    {field_condition, 1},
    {field_consequence, 3},
  [20] =
    {field_body, 5},
    {field_function, 0},
    {field_params, 2},
};

static const TSSymbol ts_alias_sequences[PRODUCTION_ID_COUNT][MAX_ALIAS_SEQUENCE_LENGTH] = {
  [0] = {0},
  [1] = {
    [1] = sym__string_end,
  },
  [3] = {
    [1] = sym__string_content,
    [2] = sym__string_end,
  },
  [5] = {
    [2] = sym__string_end,
  },
  [10] = {
    [2] = sym__string_content,
    [3] = sym__string_end,
  },
};

static const uint16_t ts_non_terminal_alias_map[] = {
  aux_sym__str_double, 2,
    aux_sym__str_double,
    sym__string_content,
  aux_sym__str_single, 2,
    aux_sym__str_single,
    sym__string_content,
  0,
};

static const TSStateId ts_primary_state_ids[STATE_COUNT] = {
  [0] = 0,
  [1] = 1,
  [2] = 2,
  [3] = 2,
  [4] = 4,
  [5] = 4,
  [6] = 6,
  [7] = 7,
  [8] = 7,
  [9] = 9,
  [10] = 10,
  [11] = 6,
  [12] = 9,
  [13] = 13,
  [14] = 14,
  [15] = 14,
  [16] = 16,
  [17] = 16,
  [18] = 18,
  [19] = 18,
  [20] = 20,
  [21] = 21,
  [22] = 20,
  [23] = 21,
  [24] = 24,
  [25] = 25,
  [26] = 26,
  [27] = 27,
  [28] = 28,
  [29] = 29,
  [30] = 30,
  [31] = 31,
  [32] = 32,
  [33] = 33,
  [34] = 34,
  [35] = 35,
  [36] = 36,
  [37] = 37,
  [38] = 32,
  [39] = 36,
  [40] = 40,
  [41] = 41,
  [42] = 26,
  [43] = 43,
  [44] = 44,
  [45] = 45,
  [46] = 27,
  [47] = 40,
  [48] = 48,
  [49] = 49,
  [50] = 29,
  [51] = 51,
  [52] = 52,
  [53] = 53,
  [54] = 54,
  [55] = 55,
  [56] = 56,
  [57] = 57,
  [58] = 33,
  [59] = 59,
  [60] = 60,
  [61] = 35,
  [62] = 53,
  [63] = 63,
  [64] = 64,
  [65] = 65,
  [66] = 66,
  [67] = 24,
  [68] = 56,
  [69] = 57,
  [70] = 59,
  [71] = 64,
  [72] = 52,
  [73] = 25,
  [74] = 66,
  [75] = 75,
  [76] = 76,
  [77] = 77,
  [78] = 75,
  [79] = 54,
  [80] = 65,
  [81] = 76,
  [82] = 77,
  [83] = 83,
  [84] = 84,
  [85] = 85,
  [86] = 86,
  [87] = 87,
  [88] = 88,
  [89] = 89,
  [90] = 90,
  [91] = 91,
  [92] = 92,
  [93] = 93,
  [94] = 94,
  [95] = 95,
  [96] = 96,
  [97] = 97,
  [98] = 98,
  [99] = 99,
  [100] = 100,
  [101] = 101,
  [102] = 102,
  [103] = 103,
  [104] = 104,
  [105] = 103,
  [106] = 106,
  [107] = 107,
  [108] = 108,
  [109] = 109,
  [110] = 110,
  [111] = 111,
  [112] = 112,
  [113] = 113,
  [114] = 114,
  [115] = 115,
  [116] = 116,
  [117] = 117,
  [118] = 118,
  [119] = 119,
  [120] = 120,
  [121] = 121,
  [122] = 122,
  [123] = 123,
  [124] = 124,
  [125] = 125,
  [126] = 126,
  [127] = 127,
  [128] = 128,
  [129] = 129,
  [130] = 130,
  [131] = 131,
  [132] = 132,
  [133] = 133,
  [134] = 134,
  [135] = 135,
  [136] = 136,
  [137] = 137,
  [138] = 138,
  [139] = 139,
  [140] = 140,
  [141] = 141,
  [142] = 142,
  [143] = 143,
  [144] = 144,
  [145] = 145,
  [146] = 146,
  [147] = 147,
  [148] = 148,
  [149] = 149,
  [150] = 150,
  [151] = 151,
  [152] = 152,
  [153] = 93,
  [154] = 154,
  [155] = 88,
  [156] = 90,
  [157] = 91,
  [158] = 92,
  [159] = 94,
  [160] = 89,
  [161] = 83,
  [162] = 101,
  [163] = 96,
  [164] = 98,
  [165] = 106,
  [166] = 166,
  [167] = 84,
  [168] = 99,
  [169] = 169,
  [170] = 100,
  [171] = 171,
  [172] = 172,
  [173] = 95,
  [174] = 166,
  [175] = 86,
  [176] = 87,
  [177] = 172,
  [178] = 97,
  [179] = 171,
  [180] = 85,
  [181] = 181,
  [182] = 182,
  [183] = 183,
  [184] = 184,
  [185] = 184,
  [186] = 186,
  [187] = 187,
  [188] = 187,
  [189] = 189,
  [190] = 182,
  [191] = 191,
  [192] = 186,
  [193] = 191,
  [194] = 183,
  [195] = 113,
  [196] = 141,
  [197] = 109,
  [198] = 145,
  [199] = 116,
  [200] = 104,
  [201] = 201,
  [202] = 102,
  [203] = 203,
  [204] = 204,
  [205] = 205,
  [206] = 206,
  [207] = 206,
  [208] = 208,
  [209] = 209,
  [210] = 210,
  [211] = 128,
  [212] = 127,
  [213] = 122,
  [214] = 139,
  [215] = 129,
  [216] = 140,
  [217] = 112,
  [218] = 126,
  [219] = 142,
  [220] = 143,
  [221] = 138,
  [222] = 137,
  [223] = 124,
  [224] = 130,
  [225] = 146,
  [226] = 107,
  [227] = 114,
  [228] = 111,
  [229] = 120,
  [230] = 110,
  [231] = 121,
  [232] = 123,
  [233] = 136,
  [234] = 117,
  [235] = 133,
  [236] = 115,
  [237] = 119,
  [238] = 108,
  [239] = 239,
  [240] = 239,
  [241] = 241,
  [242] = 241,
  [243] = 243,
  [244] = 243,
  [245] = 245,
  [246] = 246,
  [247] = 247,
  [248] = 248,
  [249] = 249,
  [250] = 250,
  [251] = 251,
  [252] = 252,
  [253] = 253,
  [254] = 254,
  [255] = 255,
  [256] = 256,
  [257] = 255,
  [258] = 254,
  [259] = 259,
  [260] = 259,
  [261] = 261,
  [262] = 261,
  [263] = 263,
  [264] = 264,
  [265] = 265,
  [266] = 263,
  [267] = 267,
  [268] = 268,
  [269] = 269,
  [270] = 270,
  [271] = 271,
  [272] = 272,
  [273] = 273,
  [274] = 274,
  [275] = 275,
  [276] = 276,
  [277] = 277,
  [278] = 278,
  [279] = 279,
  [280] = 275,
  [281] = 281,
  [282] = 282,
  [283] = 283,
  [284] = 284,
  [285] = 285,
  [286] = 286,
  [287] = 276,
  [288] = 274,
  [289] = 289,
  [290] = 273,
  [291] = 291,
  [292] = 292,
  [293] = 293,
  [294] = 294,
  [295] = 281,
  [296] = 285,
  [297] = 297,
  [298] = 271,
  [299] = 299,
  [300] = 286,
  [301] = 301,
  [302] = 301,
  [303] = 303,
  [304] = 304,
  [305] = 305,
  [306] = 306,
  [307] = 307,
  [308] = 308,
  [309] = 305,
  [310] = 310,
  [311] = 311,
  [312] = 312,
  [313] = 303,
  [314] = 314,
  [315] = 315,
  [316] = 316,
  [317] = 317,
  [318] = 318,
  [319] = 319,
  [320] = 320,
  [321] = 321,
  [322] = 322,
  [323] = 321,
  [324] = 324,
  [325] = 325,
  [326] = 304,
  [327] = 307,
  [328] = 328,
  [329] = 329,
  [330] = 330,
  [331] = 331,
  [332] = 332,
  [333] = 333,
  [334] = 334,
  [335] = 334,
  [336] = 336,
  [337] = 337,
  [338] = 338,
  [339] = 339,
  [340] = 340,
  [341] = 336,
  [342] = 342,
  [343] = 343,
  [344] = 344,
  [345] = 345,
  [346] = 346,
  [347] = 346,
  [348] = 338,
  [349] = 349,
  [350] = 350,
  [351] = 351,
  [352] = 352,
  [353] = 353,
  [354] = 354,
  [355] = 355,
  [356] = 356,
  [357] = 357,
  [358] = 352,
  [359] = 357,
  [360] = 360,
  [361] = 361,
  [362] = 361,
  [363] = 363,
  [364] = 364,
  [365] = 365,
  [366] = 365,
  [367] = 354,
  [368] = 368,
  [369] = 363,
  [370] = 370,
  [371] = 371,
  [372] = 372,
  [373] = 373,
  [374] = 374,
  [375] = 375,
  [376] = 376,
  [377] = 377,
  [378] = 370,
  [379] = 379,
  [380] = 371,
  [381] = 381,
  [382] = 376,
  [383] = 383,
  [384] = 383,
  [385] = 372,
};

static bool ts_lex(TSLexer *lexer, TSStateId state) {
  START_LEXER();
  eof = lexer->eof(lexer);
  switch (state) {
    case 0:
      if (eof) ADVANCE(20);
      ADVANCE_MAP(
        '!', 58,
        '"', 73,
        '#', 22,
        '$', 23,
        '%', 39,
        '&', 52,
        '\'', 72,
        '(', 33,
        ')', 34,
        '*', 37,
        '+', 41,
        ',', 27,
        '-', 43,
        '.', 30,
        '/', 38,
        '0', 63,
        ':', 32,
        ';', 36,
        '<', 46,
        '=', 62,
        '>', 48,
        '@', 71,
        '[', 26,
        '\\', 13,
        ']', 28,
        '^', 53,
        '{', 24,
        '|', 54,
        '}', 25,
        '~', 59,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(17);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(65);
      if (('A' <= lookahead && lookahead <= '_') ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(35);
      END_STATE();
    case 1:
      if (lookahead == '\n') SKIP(4);
      if (lookahead == '"') ADVANCE(73);
      if (lookahead == '#') ADVANCE(78);
      if (lookahead == '/') ADVANCE(75);
      if (lookahead == '\\') ADVANCE(13);
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') ADVANCE(74);
      if (lookahead != 0) ADVANCE(78);
      END_STATE();
    case 2:
      if (lookahead == '\n') SKIP(5);
      if (lookahead == '#') ADVANCE(83);
      if (lookahead == '\'') ADVANCE(72);
      if (lookahead == '/') ADVANCE(80);
      if (lookahead == '\\') ADVANCE(13);
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') ADVANCE(79);
      if (lookahead != 0) ADVANCE(83);
      END_STATE();
    case 3:
      ADVANCE_MAP(
        '!', 57,
        '"', 73,
        '#', 22,
        '$', 23,
        '\'', 72,
        '(', 33,
        ')', 34,
        '+', 41,
        '-', 43,
        '.', 14,
        '/', 6,
        '0', 63,
        ':', 31,
        '@', 71,
        '[', 26,
        ']', 28,
        '{', 24,
        '~', 59,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(3);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(65);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(35);
      END_STATE();
    case 4:
      if (lookahead == '"') ADVANCE(73);
      if (lookahead == '#') ADVANCE(22);
      if (lookahead == '/') ADVANCE(6);
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(4);
      END_STATE();
    case 5:
      if (lookahead == '#') ADVANCE(22);
      if (lookahead == '\'') ADVANCE(72);
      if (lookahead == '/') ADVANCE(6);
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(5);
      END_STATE();
    case 6:
      if (lookahead == '*') ADVANCE(8);
      if (lookahead == '/') ADVANCE(22);
      END_STATE();
    case 7:
      if (lookahead == '*') ADVANCE(7);
      if (lookahead == '/') ADVANCE(21);
      if (lookahead != 0) ADVANCE(8);
      END_STATE();
    case 8:
      if (lookahead == '*') ADVANCE(7);
      if (lookahead != 0) ADVANCE(8);
      END_STATE();
    case 9:
      if (lookahead == '=') ADVANCE(51);
      END_STATE();
    case 10:
      if (lookahead == '+' ||
          lookahead == '-') ADVANCE(15);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(69);
      END_STATE();
    case 11:
      if (lookahead == '0' ||
          lookahead == '1') ADVANCE(67);
      END_STATE();
    case 12:
      if (('0' <= lookahead && lookahead <= '7')) ADVANCE(68);
      END_STATE();
    case 13:
      ADVANCE_MAP(
        '"', 84,
        '/', 84,
        '\\', 84,
        'b', 84,
        'f', 84,
        'n', 84,
        'r', 84,
        't', 84,
        'u', 84,
      );
      END_STATE();
    case 14:
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(66);
      END_STATE();
    case 15:
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(69);
      END_STATE();
    case 16:
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(70);
      END_STATE();
    case 17:
      if (eof) ADVANCE(20);
      ADVANCE_MAP(
        '!', 58,
        '"', 73,
        '#', 22,
        '$', 23,
        '%', 39,
        '&', 52,
        '\'', 72,
        '(', 33,
        ')', 34,
        '*', 37,
        '+', 41,
        ',', 27,
        '-', 43,
        '.', 30,
        '/', 38,
        '0', 63,
        ':', 32,
        ';', 36,
        '<', 46,
        '=', 62,
        '>', 48,
        '@', 71,
        '[', 26,
        ']', 28,
        '^', 53,
        '{', 24,
        '|', 54,
        '}', 25,
        '~', 59,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(17);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(65);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(35);
      END_STATE();
    case 18:
      if (eof) ADVANCE(20);
      ADVANCE_MAP(
        '!', 9,
        '#', 22,
        '%', 39,
        '&', 52,
        '(', 33,
        ')', 34,
        '*', 37,
        '+', 40,
        ',', 27,
        '-', 42,
        '.', 29,
        '/', 38,
        ':', 32,
        '<', 46,
        '=', 62,
        '>', 48,
        '[', 26,
        '^', 53,
        '{', 24,
        '|', 54,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(18);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(35);
      END_STATE();
    case 19:
      if (eof) ADVANCE(20);
      ADVANCE_MAP(
        '!', 9,
        '#', 22,
        '%', 39,
        '&', 52,
        '(', 33,
        ')', 34,
        '*', 37,
        '+', 40,
        ',', 27,
        '-', 42,
        '.', 29,
        '/', 38,
        ':', 31,
        ';', 36,
        '<', 46,
        '=', 62,
        '>', 48,
        '[', 26,
        ']', 28,
        '^', 53,
        '{', 24,
        '|', 54,
        '}', 25,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(19);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(35);
      END_STATE();
    case 20:
      ACCEPT_TOKEN(ts_builtin_sym_end);
      END_STATE();
    case 21:
      ACCEPT_TOKEN(sym_comment);
      END_STATE();
    case 22:
      ACCEPT_TOKEN(sym_comment);
      if (lookahead != 0 &&
          lookahead != '\n') ADVANCE(22);
      END_STATE();
    case 23:
      ACCEPT_TOKEN(sym_dollar);
      END_STATE();
    case 24:
      ACCEPT_TOKEN(anon_sym_LBRACE);
      END_STATE();
    case 25:
      ACCEPT_TOKEN(anon_sym_RBRACE);
      END_STATE();
    case 26:
      ACCEPT_TOKEN(anon_sym_LBRACK);
      END_STATE();
    case 27:
      ACCEPT_TOKEN(anon_sym_COMMA);
      END_STATE();
    case 28:
      ACCEPT_TOKEN(anon_sym_RBRACK);
      END_STATE();
    case 29:
      ACCEPT_TOKEN(anon_sym_DOT);
      END_STATE();
    case 30:
      ACCEPT_TOKEN(anon_sym_DOT);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(66);
      END_STATE();
    case 31:
      ACCEPT_TOKEN(anon_sym_COLON);
      END_STATE();
    case 32:
      ACCEPT_TOKEN(anon_sym_COLON);
      if (lookahead == ':') ADVANCE(60);
      END_STATE();
    case 33:
      ACCEPT_TOKEN(anon_sym_LPAREN);
      END_STATE();
    case 34:
      ACCEPT_TOKEN(anon_sym_RPAREN);
      END_STATE();
    case 35:
      ACCEPT_TOKEN(sym__ident);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(35);
      END_STATE();
    case 36:
      ACCEPT_TOKEN(anon_sym_SEMI);
      END_STATE();
    case 37:
      ACCEPT_TOKEN(anon_sym_STAR);
      END_STATE();
    case 38:
      ACCEPT_TOKEN(anon_sym_SLASH);
      if (lookahead == '*') ADVANCE(8);
      if (lookahead == '/') ADVANCE(22);
      END_STATE();
    case 39:
      ACCEPT_TOKEN(anon_sym_PERCENT);
      END_STATE();
    case 40:
      ACCEPT_TOKEN(anon_sym_PLUS);
      END_STATE();
    case 41:
      ACCEPT_TOKEN(anon_sym_PLUS);
      if (lookahead == '0') ADVANCE(64);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(65);
      END_STATE();
    case 42:
      ACCEPT_TOKEN(anon_sym_DASH);
      END_STATE();
    case 43:
      ACCEPT_TOKEN(anon_sym_DASH);
      if (lookahead == '0') ADVANCE(64);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(65);
      END_STATE();
    case 44:
      ACCEPT_TOKEN(anon_sym_LT_LT);
      END_STATE();
    case 45:
      ACCEPT_TOKEN(anon_sym_GT_GT);
      END_STATE();
    case 46:
      ACCEPT_TOKEN(anon_sym_LT);
      if (lookahead == '<') ADVANCE(44);
      if (lookahead == '=') ADVANCE(47);
      END_STATE();
    case 47:
      ACCEPT_TOKEN(anon_sym_LT_EQ);
      END_STATE();
    case 48:
      ACCEPT_TOKEN(anon_sym_GT);
      if (lookahead == '=') ADVANCE(49);
      if (lookahead == '>') ADVANCE(45);
      END_STATE();
    case 49:
      ACCEPT_TOKEN(anon_sym_GT_EQ);
      END_STATE();
    case 50:
      ACCEPT_TOKEN(anon_sym_EQ_EQ);
      END_STATE();
    case 51:
      ACCEPT_TOKEN(anon_sym_BANG_EQ);
      END_STATE();
    case 52:
      ACCEPT_TOKEN(sym_bitand);
      if (lookahead == '&') ADVANCE(55);
      END_STATE();
    case 53:
      ACCEPT_TOKEN(sym_bitxor);
      END_STATE();
    case 54:
      ACCEPT_TOKEN(sym_bitor);
      if (lookahead == '|') ADVANCE(56);
      END_STATE();
    case 55:
      ACCEPT_TOKEN(sym_and);
      END_STATE();
    case 56:
      ACCEPT_TOKEN(sym_or);
      END_STATE();
    case 57:
      ACCEPT_TOKEN(anon_sym_BANG);
      END_STATE();
    case 58:
      ACCEPT_TOKEN(anon_sym_BANG);
      if (lookahead == '=') ADVANCE(51);
      END_STATE();
    case 59:
      ACCEPT_TOKEN(anon_sym_TILDE);
      END_STATE();
    case 60:
      ACCEPT_TOKEN(anon_sym_COLON_COLON);
      if (lookahead == ':') ADVANCE(61);
      END_STATE();
    case 61:
      ACCEPT_TOKEN(anon_sym_COLON_COLON_COLON);
      END_STATE();
    case 62:
      ACCEPT_TOKEN(anon_sym_EQ);
      if (lookahead == '=') ADVANCE(50);
      END_STATE();
    case 63:
      ACCEPT_TOKEN(sym__number);
      ADVANCE_MAP(
        '.', 66,
        'B', 11,
        'b', 11,
        'E', 10,
        'e', 10,
        'O', 12,
        'o', 12,
        'X', 16,
        'x', 16,
      );
      END_STATE();
    case 64:
      ACCEPT_TOKEN(sym__number);
      if (lookahead == '.') ADVANCE(66);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(10);
      END_STATE();
    case 65:
      ACCEPT_TOKEN(sym__number);
      if (lookahead == '.') ADVANCE(66);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(10);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(65);
      END_STATE();
    case 66:
      ACCEPT_TOKEN(sym__number);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(10);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(66);
      END_STATE();
    case 67:
      ACCEPT_TOKEN(sym__number);
      if (lookahead == '0' ||
          lookahead == '1') ADVANCE(67);
      END_STATE();
    case 68:
      ACCEPT_TOKEN(sym__number);
      if (('0' <= lookahead && lookahead <= '7')) ADVANCE(68);
      END_STATE();
    case 69:
      ACCEPT_TOKEN(sym__number);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(69);
      END_STATE();
    case 70:
      ACCEPT_TOKEN(sym__number);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(70);
      END_STATE();
    case 71:
      ACCEPT_TOKEN(anon_sym_AT);
      END_STATE();
    case 72:
      ACCEPT_TOKEN(sym__single);
      END_STATE();
    case 73:
      ACCEPT_TOKEN(sym__double);
      END_STATE();
    case 74:
      ACCEPT_TOKEN(aux_sym__str_double_token1);
      if (lookahead == '#') ADVANCE(78);
      if (lookahead == '/') ADVANCE(75);
      if (lookahead == '\t' ||
          (0x0b <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') ADVANCE(74);
      if (lookahead != 0 &&
          (lookahead < '\t' || '\r' < lookahead) &&
          lookahead != '"' &&
          lookahead != '#' &&
          lookahead != '\\') ADVANCE(78);
      END_STATE();
    case 75:
      ACCEPT_TOKEN(aux_sym__str_double_token1);
      if (lookahead == '*') ADVANCE(77);
      if (lookahead == '/') ADVANCE(78);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '"' &&
          lookahead != '\\') ADVANCE(78);
      END_STATE();
    case 76:
      ACCEPT_TOKEN(aux_sym__str_double_token1);
      if (lookahead == '*') ADVANCE(76);
      if (lookahead == '/') ADVANCE(78);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '"' &&
          lookahead != '\\') ADVANCE(77);
      END_STATE();
    case 77:
      ACCEPT_TOKEN(aux_sym__str_double_token1);
      if (lookahead == '*') ADVANCE(76);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '"' &&
          lookahead != '\\') ADVANCE(77);
      END_STATE();
    case 78:
      ACCEPT_TOKEN(aux_sym__str_double_token1);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '"' &&
          lookahead != '\\') ADVANCE(78);
      END_STATE();
    case 79:
      ACCEPT_TOKEN(aux_sym__str_single_token1);
      if (lookahead == '#') ADVANCE(83);
      if (lookahead == '/') ADVANCE(80);
      if (lookahead == '\t' ||
          (0x0b <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') ADVANCE(79);
      if (lookahead != 0 &&
          (lookahead < '\t' || '\r' < lookahead) &&
          lookahead != '\'' &&
          lookahead != '\\') ADVANCE(83);
      END_STATE();
    case 80:
      ACCEPT_TOKEN(aux_sym__str_single_token1);
      if (lookahead == '*') ADVANCE(82);
      if (lookahead == '/') ADVANCE(83);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\'' &&
          lookahead != '\\') ADVANCE(83);
      END_STATE();
    case 81:
      ACCEPT_TOKEN(aux_sym__str_single_token1);
      if (lookahead == '*') ADVANCE(81);
      if (lookahead == '/') ADVANCE(83);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\'' &&
          lookahead != '\\') ADVANCE(82);
      END_STATE();
    case 82:
      ACCEPT_TOKEN(aux_sym__str_single_token1);
      if (lookahead == '*') ADVANCE(81);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\'' &&
          lookahead != '\\') ADVANCE(82);
      END_STATE();
    case 83:
      ACCEPT_TOKEN(aux_sym__str_single_token1);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\'' &&
          lookahead != '\\') ADVANCE(83);
      END_STATE();
    case 84:
      ACCEPT_TOKEN(sym_escape_sequence);
      END_STATE();
    default:
      return false;
  }
}

static bool ts_lex_keywords(TSLexer *lexer, TSStateId state) {
  START_LEXER();
  eof = lexer->eof(lexer);
  switch (state) {
    case 0:
      ADVANCE_MAP(
        'a', 1,
        'e', 2,
        'f', 3,
        'i', 4,
        'l', 5,
        'n', 6,
        's', 7,
        't', 8,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(0);
      END_STATE();
    case 1:
      if (lookahead == 's') ADVANCE(9);
      END_STATE();
    case 2:
      if (lookahead == 'l') ADVANCE(10);
      if (lookahead == 'r') ADVANCE(11);
      END_STATE();
    case 3:
      if (lookahead == 'a') ADVANCE(12);
      if (lookahead == 'o') ADVANCE(13);
      if (lookahead == 'u') ADVANCE(14);
      END_STATE();
    case 4:
      if (lookahead == 'f') ADVANCE(15);
      if (lookahead == 'm') ADVANCE(16);
      if (lookahead == 'n') ADVANCE(17);
      END_STATE();
    case 5:
      if (lookahead == 'o') ADVANCE(18);
      END_STATE();
    case 6:
      if (lookahead == 'u') ADVANCE(19);
      END_STATE();
    case 7:
      if (lookahead == 'e') ADVANCE(20);
      if (lookahead == 'u') ADVANCE(21);
      END_STATE();
    case 8:
      if (lookahead == 'a') ADVANCE(22);
      if (lookahead == 'h') ADVANCE(23);
      if (lookahead == 'r') ADVANCE(24);
      END_STATE();
    case 9:
      if (lookahead == 's') ADVANCE(25);
      END_STATE();
    case 10:
      if (lookahead == 's') ADVANCE(26);
      END_STATE();
    case 11:
      if (lookahead == 'r') ADVANCE(27);
      END_STATE();
    case 12:
      if (lookahead == 'l') ADVANCE(28);
      END_STATE();
    case 13:
      if (lookahead == 'r') ADVANCE(29);
      END_STATE();
    case 14:
      if (lookahead == 'n') ADVANCE(30);
      END_STATE();
    case 15:
      ACCEPT_TOKEN(anon_sym_if);
      END_STATE();
    case 16:
      if (lookahead == 'p') ADVANCE(31);
      END_STATE();
    case 17:
      ACCEPT_TOKEN(anon_sym_in);
      END_STATE();
    case 18:
      if (lookahead == 'c') ADVANCE(32);
      END_STATE();
    case 19:
      if (lookahead == 'l') ADVANCE(33);
      END_STATE();
    case 20:
      if (lookahead == 'l') ADVANCE(34);
      END_STATE();
    case 21:
      if (lookahead == 'p') ADVANCE(35);
      END_STATE();
    case 22:
      if (lookahead == 'i') ADVANCE(36);
      END_STATE();
    case 23:
      if (lookahead == 'e') ADVANCE(37);
      END_STATE();
    case 24:
      if (lookahead == 'u') ADVANCE(38);
      END_STATE();
    case 25:
      if (lookahead == 'e') ADVANCE(39);
      END_STATE();
    case 26:
      if (lookahead == 'e') ADVANCE(40);
      END_STATE();
    case 27:
      if (lookahead == 'o') ADVANCE(41);
      END_STATE();
    case 28:
      if (lookahead == 's') ADVANCE(42);
      END_STATE();
    case 29:
      ACCEPT_TOKEN(anon_sym_for);
      END_STATE();
    case 30:
      if (lookahead == 'c') ADVANCE(43);
      END_STATE();
    case 31:
      if (lookahead == 'o') ADVANCE(44);
      END_STATE();
    case 32:
      if (lookahead == 'a') ADVANCE(45);
      END_STATE();
    case 33:
      if (lookahead == 'l') ADVANCE(46);
      END_STATE();
    case 34:
      if (lookahead == 'f') ADVANCE(47);
      END_STATE();
    case 35:
      if (lookahead == 'e') ADVANCE(48);
      END_STATE();
    case 36:
      if (lookahead == 'l') ADVANCE(49);
      END_STATE();
    case 37:
      if (lookahead == 'n') ADVANCE(50);
      END_STATE();
    case 38:
      if (lookahead == 'e') ADVANCE(51);
      END_STATE();
    case 39:
      if (lookahead == 'r') ADVANCE(52);
      END_STATE();
    case 40:
      ACCEPT_TOKEN(anon_sym_else);
      END_STATE();
    case 41:
      if (lookahead == 'r') ADVANCE(53);
      END_STATE();
    case 42:
      if (lookahead == 'e') ADVANCE(54);
      END_STATE();
    case 43:
      if (lookahead == 't') ADVANCE(55);
      END_STATE();
    case 44:
      if (lookahead == 'r') ADVANCE(56);
      END_STATE();
    case 45:
      if (lookahead == 'l') ADVANCE(57);
      END_STATE();
    case 46:
      ACCEPT_TOKEN(sym_null);
      END_STATE();
    case 47:
      ACCEPT_TOKEN(sym_self);
      END_STATE();
    case 48:
      if (lookahead == 'r') ADVANCE(58);
      END_STATE();
    case 49:
      if (lookahead == 's') ADVANCE(59);
      END_STATE();
    case 50:
      ACCEPT_TOKEN(anon_sym_then);
      END_STATE();
    case 51:
      ACCEPT_TOKEN(sym_true);
      END_STATE();
    case 52:
      if (lookahead == 't') ADVANCE(60);
      END_STATE();
    case 53:
      ACCEPT_TOKEN(anon_sym_error);
      END_STATE();
    case 54:
      ACCEPT_TOKEN(sym_false);
      END_STATE();
    case 55:
      if (lookahead == 'i') ADVANCE(61);
      END_STATE();
    case 56:
      if (lookahead == 't') ADVANCE(62);
      END_STATE();
    case 57:
      ACCEPT_TOKEN(sym_local);
      END_STATE();
    case 58:
      ACCEPT_TOKEN(sym_super);
      END_STATE();
    case 59:
      if (lookahead == 't') ADVANCE(63);
      END_STATE();
    case 60:
      ACCEPT_TOKEN(anon_sym_assert);
      END_STATE();
    case 61:
      if (lookahead == 'o') ADVANCE(64);
      END_STATE();
    case 62:
      ACCEPT_TOKEN(anon_sym_import);
      if (lookahead == 's') ADVANCE(65);
      END_STATE();
    case 63:
      if (lookahead == 'r') ADVANCE(66);
      END_STATE();
    case 64:
      if (lookahead == 'n') ADVANCE(67);
      END_STATE();
    case 65:
      if (lookahead == 't') ADVANCE(68);
      END_STATE();
    case 66:
      if (lookahead == 'i') ADVANCE(69);
      END_STATE();
    case 67:
      ACCEPT_TOKEN(anon_sym_function);
      END_STATE();
    case 68:
      if (lookahead == 'r') ADVANCE(70);
      END_STATE();
    case 69:
      if (lookahead == 'c') ADVANCE(71);
      END_STATE();
    case 70:
      ACCEPT_TOKEN(anon_sym_importstr);
      END_STATE();
    case 71:
      if (lookahead == 't') ADVANCE(72);
      END_STATE();
    case 72:
      ACCEPT_TOKEN(sym_tailstrict);
      END_STATE();
    default:
      return false;
  }
}

static const TSLexMode ts_lex_modes[STATE_COUNT] = {
  [0] = {.lex_state = 0, .external_lex_state = 1},
  [1] = {.lex_state = 3, .external_lex_state = 2},
  [2] = {.lex_state = 3, .external_lex_state = 2},
  [3] = {.lex_state = 3, .external_lex_state = 2},
  [4] = {.lex_state = 3, .external_lex_state = 2},
  [5] = {.lex_state = 3, .external_lex_state = 2},
  [6] = {.lex_state = 3, .external_lex_state = 2},
  [7] = {.lex_state = 3, .external_lex_state = 2},
  [8] = {.lex_state = 3, .external_lex_state = 2},
  [9] = {.lex_state = 3, .external_lex_state = 2},
  [10] = {.lex_state = 3, .external_lex_state = 2},
  [11] = {.lex_state = 3, .external_lex_state = 2},
  [12] = {.lex_state = 3, .external_lex_state = 2},
  [13] = {.lex_state = 3, .external_lex_state = 2},
  [14] = {.lex_state = 3, .external_lex_state = 2},
  [15] = {.lex_state = 3, .external_lex_state = 2},
  [16] = {.lex_state = 3, .external_lex_state = 2},
  [17] = {.lex_state = 3, .external_lex_state = 2},
  [18] = {.lex_state = 3, .external_lex_state = 2},
  [19] = {.lex_state = 3, .external_lex_state = 2},
  [20] = {.lex_state = 3, .external_lex_state = 2},
  [21] = {.lex_state = 3, .external_lex_state = 2},
  [22] = {.lex_state = 3, .external_lex_state = 2},
  [23] = {.lex_state = 3, .external_lex_state = 2},
  [24] = {.lex_state = 3, .external_lex_state = 2},
  [25] = {.lex_state = 3, .external_lex_state = 2},
  [26] = {.lex_state = 3, .external_lex_state = 2},
  [27] = {.lex_state = 3, .external_lex_state = 2},
  [28] = {.lex_state = 3, .external_lex_state = 2},
  [29] = {.lex_state = 3, .external_lex_state = 2},
  [30] = {.lex_state = 3, .external_lex_state = 2},
  [31] = {.lex_state = 3, .external_lex_state = 2},
  [32] = {.lex_state = 3, .external_lex_state = 2},
  [33] = {.lex_state = 3, .external_lex_state = 2},
  [34] = {.lex_state = 3, .external_lex_state = 2},
  [35] = {.lex_state = 3, .external_lex_state = 2},
  [36] = {.lex_state = 3, .external_lex_state = 2},
  [37] = {.lex_state = 3, .external_lex_state = 2},
  [38] = {.lex_state = 3, .external_lex_state = 2},
  [39] = {.lex_state = 3, .external_lex_state = 2},
  [40] = {.lex_state = 3, .external_lex_state = 2},
  [41] = {.lex_state = 3, .external_lex_state = 2},
  [42] = {.lex_state = 3, .external_lex_state = 2},
  [43] = {.lex_state = 3, .external_lex_state = 2},
  [44] = {.lex_state = 3, .external_lex_state = 2},
  [45] = {.lex_state = 3, .external_lex_state = 2},
  [46] = {.lex_state = 3, .external_lex_state = 2},
  [47] = {.lex_state = 3, .external_lex_state = 2},
  [48] = {.lex_state = 3, .external_lex_state = 2},
  [49] = {.lex_state = 3, .external_lex_state = 2},
  [50] = {.lex_state = 3, .external_lex_state = 2},
  [51] = {.lex_state = 3, .external_lex_state = 2},
  [52] = {.lex_state = 3, .external_lex_state = 2},
  [53] = {.lex_state = 3, .external_lex_state = 2},
  [54] = {.lex_state = 3, .external_lex_state = 2},
  [55] = {.lex_state = 3, .external_lex_state = 2},
  [56] = {.lex_state = 3, .external_lex_state = 2},
  [57] = {.lex_state = 3, .external_lex_state = 2},
  [58] = {.lex_state = 3, .external_lex_state = 2},
  [59] = {.lex_state = 3, .external_lex_state = 2},
  [60] = {.lex_state = 3, .external_lex_state = 2},
  [61] = {.lex_state = 3, .external_lex_state = 2},
  [62] = {.lex_state = 3, .external_lex_state = 2},
  [63] = {.lex_state = 3, .external_lex_state = 2},
  [64] = {.lex_state = 3, .external_lex_state = 2},
  [65] = {.lex_state = 3, .external_lex_state = 2},
  [66] = {.lex_state = 3, .external_lex_state = 2},
  [67] = {.lex_state = 3, .external_lex_state = 2},
  [68] = {.lex_state = 3, .external_lex_state = 2},
  [69] = {.lex_state = 3, .external_lex_state = 2},
  [70] = {.lex_state = 3, .external_lex_state = 2},
  [71] = {.lex_state = 3, .external_lex_state = 2},
  [72] = {.lex_state = 3, .external_lex_state = 2},
  [73] = {.lex_state = 3, .external_lex_state = 2},
  [74] = {.lex_state = 3, .external_lex_state = 2},
  [75] = {.lex_state = 3, .external_lex_state = 2},
  [76] = {.lex_state = 3, .external_lex_state = 2},
  [77] = {.lex_state = 3, .external_lex_state = 2},
  [78] = {.lex_state = 3, .external_lex_state = 2},
  [79] = {.lex_state = 3, .external_lex_state = 2},
  [80] = {.lex_state = 3, .external_lex_state = 2},
  [81] = {.lex_state = 3, .external_lex_state = 2},
  [82] = {.lex_state = 3, .external_lex_state = 2},
  [83] = {.lex_state = 19},
  [84] = {.lex_state = 19},
  [85] = {.lex_state = 19},
  [86] = {.lex_state = 19},
  [87] = {.lex_state = 19},
  [88] = {.lex_state = 19},
  [89] = {.lex_state = 19},
  [90] = {.lex_state = 19},
  [91] = {.lex_state = 19},
  [92] = {.lex_state = 19},
  [93] = {.lex_state = 19},
  [94] = {.lex_state = 19},
  [95] = {.lex_state = 19},
  [96] = {.lex_state = 19},
  [97] = {.lex_state = 19},
  [98] = {.lex_state = 19},
  [99] = {.lex_state = 19},
  [100] = {.lex_state = 19},
  [101] = {.lex_state = 19},
  [102] = {.lex_state = 19},
  [103] = {.lex_state = 19},
  [104] = {.lex_state = 19},
  [105] = {.lex_state = 19},
  [106] = {.lex_state = 19},
  [107] = {.lex_state = 19},
  [108] = {.lex_state = 19},
  [109] = {.lex_state = 19},
  [110] = {.lex_state = 19},
  [111] = {.lex_state = 19},
  [112] = {.lex_state = 19},
  [113] = {.lex_state = 19},
  [114] = {.lex_state = 19},
  [115] = {.lex_state = 19},
  [116] = {.lex_state = 19},
  [117] = {.lex_state = 19},
  [118] = {.lex_state = 19},
  [119] = {.lex_state = 19},
  [120] = {.lex_state = 19},
  [121] = {.lex_state = 19},
  [122] = {.lex_state = 19},
  [123] = {.lex_state = 19},
  [124] = {.lex_state = 19},
  [125] = {.lex_state = 19},
  [126] = {.lex_state = 19},
  [127] = {.lex_state = 19},
  [128] = {.lex_state = 19},
  [129] = {.lex_state = 19},
  [130] = {.lex_state = 19},
  [131] = {.lex_state = 19},
  [132] = {.lex_state = 19},
  [133] = {.lex_state = 19},
  [134] = {.lex_state = 19},
  [135] = {.lex_state = 19},
  [136] = {.lex_state = 19},
  [137] = {.lex_state = 19},
  [138] = {.lex_state = 19},
  [139] = {.lex_state = 19},
  [140] = {.lex_state = 19},
  [141] = {.lex_state = 19},
  [142] = {.lex_state = 19},
  [143] = {.lex_state = 19},
  [144] = {.lex_state = 19},
  [145] = {.lex_state = 19},
  [146] = {.lex_state = 19},
  [147] = {.lex_state = 19},
  [148] = {.lex_state = 19},
  [149] = {.lex_state = 19},
  [150] = {.lex_state = 19},
  [151] = {.lex_state = 19},
  [152] = {.lex_state = 19},
  [153] = {.lex_state = 19},
  [154] = {.lex_state = 19},
  [155] = {.lex_state = 19},
  [156] = {.lex_state = 19},
  [157] = {.lex_state = 19},
  [158] = {.lex_state = 19},
  [159] = {.lex_state = 19},
  [160] = {.lex_state = 19},
  [161] = {.lex_state = 19},
  [162] = {.lex_state = 19},
  [163] = {.lex_state = 19},
  [164] = {.lex_state = 19},
  [165] = {.lex_state = 18},
  [166] = {.lex_state = 19},
  [167] = {.lex_state = 19},
  [168] = {.lex_state = 19},
  [169] = {.lex_state = 19},
  [170] = {.lex_state = 19},
  [171] = {.lex_state = 19},
  [172] = {.lex_state = 19},
  [173] = {.lex_state = 19},
  [174] = {.lex_state = 19},
  [175] = {.lex_state = 19},
  [176] = {.lex_state = 19},
  [177] = {.lex_state = 19},
  [178] = {.lex_state = 19},
  [179] = {.lex_state = 19},
  [180] = {.lex_state = 19},
  [181] = {.lex_state = 19},
  [182] = {.lex_state = 19},
  [183] = {.lex_state = 19},
  [184] = {.lex_state = 19},
  [185] = {.lex_state = 19},
  [186] = {.lex_state = 19},
  [187] = {.lex_state = 19},
  [188] = {.lex_state = 19},
  [189] = {.lex_state = 19},
  [190] = {.lex_state = 19},
  [191] = {.lex_state = 19},
  [192] = {.lex_state = 19},
  [193] = {.lex_state = 19},
  [194] = {.lex_state = 19},
  [195] = {.lex_state = 18},
  [196] = {.lex_state = 18},
  [197] = {.lex_state = 18},
  [198] = {.lex_state = 18},
  [199] = {.lex_state = 18},
  [200] = {.lex_state = 19},
  [201] = {.lex_state = 3, .external_lex_state = 2},
  [202] = {.lex_state = 19},
  [203] = {.lex_state = 3, .external_lex_state = 2},
  [204] = {.lex_state = 19},
  [205] = {.lex_state = 3, .external_lex_state = 2},
  [206] = {.lex_state = 3, .external_lex_state = 2},
  [207] = {.lex_state = 3, .external_lex_state = 2},
  [208] = {.lex_state = 3, .external_lex_state = 2},
  [209] = {.lex_state = 3, .external_lex_state = 2},
  [210] = {.lex_state = 3, .external_lex_state = 2},
  [211] = {.lex_state = 19},
  [212] = {.lex_state = 19},
  [213] = {.lex_state = 19},
  [214] = {.lex_state = 19},
  [215] = {.lex_state = 19},
  [216] = {.lex_state = 19},
  [217] = {.lex_state = 19},
  [218] = {.lex_state = 19},
  [219] = {.lex_state = 19},
  [220] = {.lex_state = 19},
  [221] = {.lex_state = 19},
  [222] = {.lex_state = 19},
  [223] = {.lex_state = 19},
  [224] = {.lex_state = 19},
  [225] = {.lex_state = 19},
  [226] = {.lex_state = 19},
  [227] = {.lex_state = 19},
  [228] = {.lex_state = 19},
  [229] = {.lex_state = 19},
  [230] = {.lex_state = 19},
  [231] = {.lex_state = 19},
  [232] = {.lex_state = 19},
  [233] = {.lex_state = 19},
  [234] = {.lex_state = 19},
  [235] = {.lex_state = 19},
  [236] = {.lex_state = 19},
  [237] = {.lex_state = 19},
  [238] = {.lex_state = 19},
  [239] = {.lex_state = 0, .external_lex_state = 2},
  [240] = {.lex_state = 0, .external_lex_state = 2},
  [241] = {.lex_state = 0, .external_lex_state = 2},
  [242] = {.lex_state = 0, .external_lex_state = 2},
  [243] = {.lex_state = 0, .external_lex_state = 2},
  [244] = {.lex_state = 0, .external_lex_state = 2},
  [245] = {.lex_state = 0, .external_lex_state = 2},
  [246] = {.lex_state = 0, .external_lex_state = 2},
  [247] = {.lex_state = 0, .external_lex_state = 2},
  [248] = {.lex_state = 0},
  [249] = {.lex_state = 0},
  [250] = {.lex_state = 0},
  [251] = {.lex_state = 0},
  [252] = {.lex_state = 0},
  [253] = {.lex_state = 0, .external_lex_state = 2},
  [254] = {.lex_state = 0},
  [255] = {.lex_state = 0},
  [256] = {.lex_state = 0},
  [257] = {.lex_state = 0},
  [258] = {.lex_state = 0},
  [259] = {.lex_state = 0, .external_lex_state = 2},
  [260] = {.lex_state = 0, .external_lex_state = 2},
  [261] = {.lex_state = 0, .external_lex_state = 2},
  [262] = {.lex_state = 0, .external_lex_state = 2},
  [263] = {.lex_state = 0},
  [264] = {.lex_state = 0},
  [265] = {.lex_state = 0},
  [266] = {.lex_state = 0},
  [267] = {.lex_state = 18},
  [268] = {.lex_state = 18},
  [269] = {.lex_state = 18},
  [270] = {.lex_state = 0},
  [271] = {.lex_state = 1},
  [272] = {.lex_state = 0},
  [273] = {.lex_state = 1},
  [274] = {.lex_state = 2},
  [275] = {.lex_state = 1},
  [276] = {.lex_state = 2},
  [277] = {.lex_state = 0},
  [278] = {.lex_state = 1},
  [279] = {.lex_state = 2},
  [280] = {.lex_state = 1},
  [281] = {.lex_state = 2},
  [282] = {.lex_state = 0},
  [283] = {.lex_state = 0},
  [284] = {.lex_state = 0},
  [285] = {.lex_state = 1},
  [286] = {.lex_state = 2},
  [287] = {.lex_state = 2},
  [288] = {.lex_state = 2},
  [289] = {.lex_state = 0},
  [290] = {.lex_state = 1},
  [291] = {.lex_state = 0},
  [292] = {.lex_state = 0},
  [293] = {.lex_state = 0},
  [294] = {.lex_state = 0},
  [295] = {.lex_state = 2},
  [296] = {.lex_state = 1},
  [297] = {.lex_state = 0},
  [298] = {.lex_state = 1},
  [299] = {.lex_state = 0},
  [300] = {.lex_state = 2},
  [301] = {.lex_state = 0},
  [302] = {.lex_state = 0},
  [303] = {.lex_state = 0, .external_lex_state = 2},
  [304] = {.lex_state = 0},
  [305] = {.lex_state = 0},
  [306] = {.lex_state = 0},
  [307] = {.lex_state = 0},
  [308] = {.lex_state = 0},
  [309] = {.lex_state = 0},
  [310] = {.lex_state = 0},
  [311] = {.lex_state = 0},
  [312] = {.lex_state = 0},
  [313] = {.lex_state = 0, .external_lex_state = 2},
  [314] = {.lex_state = 1},
  [315] = {.lex_state = 2},
  [316] = {.lex_state = 0},
  [317] = {.lex_state = 0},
  [318] = {.lex_state = 0},
  [319] = {.lex_state = 0},
  [320] = {.lex_state = 0},
  [321] = {.lex_state = 0},
  [322] = {.lex_state = 0},
  [323] = {.lex_state = 0},
  [324] = {.lex_state = 0},
  [325] = {.lex_state = 0},
  [326] = {.lex_state = 0},
  [327] = {.lex_state = 0},
  [328] = {.lex_state = 0},
  [329] = {.lex_state = 0},
  [330] = {.lex_state = 0},
  [331] = {.lex_state = 0},
  [332] = {.lex_state = 0},
  [333] = {.lex_state = 0},
  [334] = {.lex_state = 0},
  [335] = {.lex_state = 0},
  [336] = {.lex_state = 0},
  [337] = {.lex_state = 0},
  [338] = {.lex_state = 19},
  [339] = {.lex_state = 0},
  [340] = {.lex_state = 0},
  [341] = {.lex_state = 0},
  [342] = {.lex_state = 0},
  [343] = {.lex_state = 0},
  [344] = {.lex_state = 0},
  [345] = {.lex_state = 0},
  [346] = {.lex_state = 0},
  [347] = {.lex_state = 0},
  [348] = {.lex_state = 19},
  [349] = {.lex_state = 0},
  [350] = {.lex_state = 0},
  [351] = {.lex_state = 0},
  [352] = {.lex_state = 0, .external_lex_state = 3},
  [353] = {.lex_state = 0},
  [354] = {.lex_state = 0},
  [355] = {.lex_state = 0},
  [356] = {.lex_state = 0},
  [357] = {.lex_state = 0},
  [358] = {.lex_state = 0, .external_lex_state = 3},
  [359] = {.lex_state = 0},
  [360] = {.lex_state = 0},
  [361] = {.lex_state = 0, .external_lex_state = 3},
  [362] = {.lex_state = 0, .external_lex_state = 3},
  [363] = {.lex_state = 0},
  [364] = {.lex_state = 0},
  [365] = {.lex_state = 0},
  [366] = {.lex_state = 0},
  [367] = {.lex_state = 0},
  [368] = {.lex_state = 0},
  [369] = {.lex_state = 0},
  [370] = {.lex_state = 0, .external_lex_state = 4},
  [371] = {.lex_state = 0},
  [372] = {.lex_state = 0, .external_lex_state = 4},
  [373] = {.lex_state = 0},
  [374] = {.lex_state = 0},
  [375] = {.lex_state = 0},
  [376] = {.lex_state = 0},
  [377] = {.lex_state = 0},
  [378] = {.lex_state = 0, .external_lex_state = 4},
  [379] = {.lex_state = 0},
  [380] = {.lex_state = 0},
  [381] = {.lex_state = 0},
  [382] = {.lex_state = 0},
  [383] = {.lex_state = 0},
  [384] = {.lex_state = 0},
  [385] = {.lex_state = 0, .external_lex_state = 4},
};

static const uint16_t ts_parse_table[LARGE_STATE_COUNT][SYMBOL_COUNT] = {
  [0] = {
    [ts_builtin_sym_end] = ACTIONS(1),
    [sym__ident] = ACTIONS(1),
    [sym_comment] = ACTIONS(3),
    [sym_null] = ACTIONS(1),
    [sym_true] = ACTIONS(1),
    [sym_false] = ACTIONS(1),
    [sym_self] = ACTIONS(1),
    [sym_dollar] = ACTIONS(1),
    [sym_super] = ACTIONS(1),
    [sym_local] = ACTIONS(1),
    [sym_tailstrict] = ACTIONS(1),
    [anon_sym_LBRACE] = ACTIONS(1),
    [anon_sym_RBRACE] = ACTIONS(1),
    [anon_sym_LBRACK] = ACTIONS(1),
    [anon_sym_COMMA] = ACTIONS(1),
    [anon_sym_RBRACK] = ACTIONS(1),
    [anon_sym_DOT] = ACTIONS(1),
    [anon_sym_COLON] = ACTIONS(1),
    [anon_sym_LPAREN] = ACTIONS(1),
    [anon_sym_RPAREN] = ACTIONS(1),
    [anon_sym_SEMI] = ACTIONS(1),
    [anon_sym_if] = ACTIONS(1),
    [anon_sym_then] = ACTIONS(1),
    [anon_sym_else] = ACTIONS(1),
    [anon_sym_STAR] = ACTIONS(1),
    [anon_sym_SLASH] = ACTIONS(1),
    [anon_sym_PERCENT] = ACTIONS(1),
    [anon_sym_PLUS] = ACTIONS(1),
    [anon_sym_DASH] = ACTIONS(1),
    [anon_sym_LT_LT] = ACTIONS(1),
    [anon_sym_GT_GT] = ACTIONS(1),
    [anon_sym_LT] = ACTIONS(1),
    [anon_sym_LT_EQ] = ACTIONS(1),
    [anon_sym_GT] = ACTIONS(1),
    [anon_sym_GT_EQ] = ACTIONS(1),
    [anon_sym_in] = ACTIONS(1),
    [anon_sym_EQ_EQ] = ACTIONS(1),
    [anon_sym_BANG_EQ] = ACTIONS(1),
    [sym_bitand] = ACTIONS(1),
    [sym_bitxor] = ACTIONS(1),
    [sym_bitor] = ACTIONS(1),
    [sym_and] = ACTIONS(1),
    [sym_or] = ACTIONS(1),
    [anon_sym_BANG] = ACTIONS(1),
    [anon_sym_TILDE] = ACTIONS(1),
    [anon_sym_function] = ACTIONS(1),
    [anon_sym_import] = ACTIONS(1),
    [anon_sym_importstr] = ACTIONS(1),
    [anon_sym_error] = ACTIONS(1),
    [anon_sym_COLON_COLON] = ACTIONS(1),
    [anon_sym_COLON_COLON_COLON] = ACTIONS(1),
    [anon_sym_for] = ACTIONS(1),
    [anon_sym_assert] = ACTIONS(1),
    [anon_sym_EQ] = ACTIONS(1),
    [sym__number] = ACTIONS(1),
    [anon_sym_AT] = ACTIONS(1),
    [sym__single] = ACTIONS(1),
    [sym__double] = ACTIONS(1),
    [sym_escape_sequence] = ACTIONS(1),
    [sym__string_start] = ACTIONS(1),
    [sym__string_content] = ACTIONS(1),
    [sym__string_end] = ACTIONS(1),
  },
  [1] = {
    [sym_document] = STATE(368),
    [sym__expr] = STATE(189),
    [sym_number] = STATE(189),
    [sym_string] = STATE(189),
    [sym_object] = STATE(189),
    [sym_array] = STATE(189),
    [sym_forloop] = STATE(189),
    [sym_fieldaccess] = STATE(189),
    [sym_indexing] = STATE(189),
    [sym_fieldaccess_super] = STATE(189),
    [sym_indexing_super] = STATE(189),
    [sym_functioncall] = STATE(189),
    [sym_id] = STATE(189),
    [sym_local_bind] = STATE(189),
    [sym_conditional] = STATE(189),
    [sym_binary] = STATE(189),
    [sym_unary] = STATE(189),
    [sym_unaryop] = STATE(32),
    [sym_implicit_plus] = STATE(189),
    [sym_anonymous_function] = STATE(189),
    [sym__assert_expr] = STATE(189),
    [sym_import] = STATE(189),
    [sym_importstr] = STATE(189),
    [sym_error] = STATE(189),
    [sym_in_super] = STATE(189),
    [sym_parenthesis] = STATE(189),
    [sym_assert] = STATE(367),
    [sym__string] = STATE(195),
    [sym__ident] = ACTIONS(5),
    [sym_comment] = ACTIONS(3),
    [sym_null] = ACTIONS(7),
    [sym_true] = ACTIONS(7),
    [sym_false] = ACTIONS(7),
    [sym_self] = ACTIONS(7),
    [sym_dollar] = ACTIONS(9),
    [sym_super] = ACTIONS(11),
    [sym_local] = ACTIONS(13),
    [anon_sym_LBRACE] = ACTIONS(15),
    [anon_sym_LBRACK] = ACTIONS(17),
    [anon_sym_LPAREN] = ACTIONS(19),
    [anon_sym_if] = ACTIONS(21),
    [anon_sym_PLUS] = ACTIONS(23),
    [anon_sym_DASH] = ACTIONS(23),
    [anon_sym_BANG] = ACTIONS(25),
    [anon_sym_TILDE] = ACTIONS(25),
    [anon_sym_function] = ACTIONS(27),
    [anon_sym_import] = ACTIONS(29),
    [anon_sym_importstr] = ACTIONS(31),
    [anon_sym_error] = ACTIONS(33),
    [anon_sym_assert] = ACTIONS(35),
    [sym__number] = ACTIONS(37),
    [anon_sym_AT] = ACTIONS(39),
    [sym__single] = ACTIONS(41),
    [sym__double] = ACTIONS(43),
    [sym__string_start] = ACTIONS(45),
  },
};

static uint16_t ts_small_parse_table[40098 / sizeof(uint16_t)];
_Static_assert(sizeof(ts_small_parse_table) == 40098, "ts_small_parse_table");

static const uint32_t ts_small_parse_table_map[] = {
  [SMALL_STATE(2)] = 0,
  [SMALL_STATE(3)] = 116,
  [SMALL_STATE(4)] = 232,
  [SMALL_STATE(5)] = 350,
  [SMALL_STATE(6)] = 468,
  [SMALL_STATE(7)] = 581,
  [SMALL_STATE(8)] = 694,
  [SMALL_STATE(9)] = 807,
  [SMALL_STATE(10)] = 920,
  [SMALL_STATE(11)] = 1035,
  [SMALL_STATE(12)] = 1148,
  [SMALL_STATE(13)] = 1261,
  [SMALL_STATE(14)] = 1376,
  [SMALL_STATE(15)] = 1486,
  [SMALL_STATE(16)] = 1596,
  [SMALL_STATE(17)] = 1706,
  [SMALL_STATE(18)] = 1816,
  [SMALL_STATE(19)] = 1926,
  [SMALL_STATE(20)] = 2036,
  [SMALL_STATE(21)] = 2146,
  [SMALL_STATE(22)] = 2256,
  [SMALL_STATE(23)] = 2366,
  [SMALL_STATE(24)] = 2476,
  [SMALL_STATE(25)] = 2583,
  [SMALL_STATE(26)] = 2690,
  [SMALL_STATE(27)] = 2797,
  [SMALL_STATE(28)] = 2904,
  [SMALL_STATE(29)] = 3011,
  [SMALL_STATE(30)] = 3118,
  [SMALL_STATE(31)] = 3225,
  [SMALL_STATE(32)] = 3332,
  [SMALL_STATE(33)] = 3439,
  [SMALL_STATE(34)] = 3546,
  [SMALL_STATE(35)] = 3653,
  [SMALL_STATE(36)] = 3760,
  [SMALL_STATE(37)] = 3867,
  [SMALL_STATE(38)] = 3974,
  [SMALL_STATE(39)] = 4081,
  [SMALL_STATE(40)] = 4188,
  [SMALL_STATE(41)] = 4295,
  [SMALL_STATE(42)] = 4402,
  [SMALL_STATE(43)] = 4509,
  [SMALL_STATE(44)] = 4616,
  [SMALL_STATE(45)] = 4723,
  [SMALL_STATE(46)] = 4830,
  [SMALL_STATE(47)] = 4937,
  [SMALL_STATE(48)] = 5044,
  [SMALL_STATE(49)] = 5151,
  [SMALL_STATE(50)] = 5258,
  [SMALL_STATE(51)] = 5365,
  [SMALL_STATE(52)] = 5472,
  [SMALL_STATE(53)] = 5579,
  [SMALL_STATE(54)] = 5686,
  [SMALL_STATE(55)] = 5793,
  [SMALL_STATE(56)] = 5900,
  [SMALL_STATE(57)] = 6007,
  [SMALL_STATE(58)] = 6114,
  [SMALL_STATE(59)] = 6221,
  [SMALL_STATE(60)] = 6328,
  [SMALL_STATE(61)] = 6435,
  [SMALL_STATE(62)] = 6542,
  [SMALL_STATE(63)] = 6649,
  [SMALL_STATE(64)] = 6756,
  [SMALL_STATE(65)] = 6863,
  [SMALL_STATE(66)] = 6970,
  [SMALL_STATE(67)] = 7077,
  [SMALL_STATE(68)] = 7184,
  [SMALL_STATE(69)] = 7291,
  [SMALL_STATE(70)] = 7398,
  [SMALL_STATE(71)] = 7505,
  [SMALL_STATE(72)] = 7612,
  [SMALL_STATE(73)] = 7719,
  [SMALL_STATE(74)] = 7826,
  [SMALL_STATE(75)] = 7933,
  [SMALL_STATE(76)] = 8040,
  [SMALL_STATE(77)] = 8147,
  [SMALL_STATE(78)] = 8254,
  [SMALL_STATE(79)] = 8361,
  [SMALL_STATE(80)] = 8468,
  [SMALL_STATE(81)] = 8575,
  [SMALL_STATE(82)] = 8682,
  [SMALL_STATE(83)] = 8789,
  [SMALL_STATE(84)] = 8874,
  [SMALL_STATE(85)] = 8939,
  [SMALL_STATE(86)] = 9030,
  [SMALL_STATE(87)] = 9121,
  [SMALL_STATE(88)] = 9200,
  [SMALL_STATE(89)] = 9273,
  [SMALL_STATE(90)] = 9358,
  [SMALL_STATE(91)] = 9429,
  [SMALL_STATE(92)] = 9498,
  [SMALL_STATE(93)] = 9563,
  [SMALL_STATE(94)] = 9656,
  [SMALL_STATE(95)] = 9743,
  [SMALL_STATE(96)] = 9834,
  [SMALL_STATE(97)] = 9917,
  [SMALL_STATE(98)] = 10008,
  [SMALL_STATE(99)] = 10089,
  [SMALL_STATE(100)] = 10180,
  [SMALL_STATE(101)] = 10271,
  [SMALL_STATE(102)] = 10362,
  [SMALL_STATE(103)] = 10406,
  [SMALL_STATE(104)] = 10500,
  [SMALL_STATE(105)] = 10544,
  [SMALL_STATE(106)] = 10638,
  [SMALL_STATE(107)] = 10680,
  [SMALL_STATE(108)] = 10721,
  [SMALL_STATE(109)] = 10762,
  [SMALL_STATE(110)] = 10803,
  [SMALL_STATE(111)] = 10844,
  [SMALL_STATE(112)] = 10885,
  [SMALL_STATE(113)] = 10926,
  [SMALL_STATE(114)] = 10967,
  [SMALL_STATE(115)] = 11008,
  [SMALL_STATE(116)] = 11049,
  [SMALL_STATE(117)] = 11090,
  [SMALL_STATE(118)] = 11131,
  [SMALL_STATE(119)] = 11216,
  [SMALL_STATE(120)] = 11257,
  [SMALL_STATE(121)] = 11298,
  [SMALL_STATE(122)] = 11339,
  [SMALL_STATE(123)] = 11380,
  [SMALL_STATE(124)] = 11421,
  [SMALL_STATE(125)] = 11462,
  [SMALL_STATE(126)] = 11553,
  [SMALL_STATE(127)] = 11594,
  [SMALL_STATE(128)] = 11635,
  [SMALL_STATE(129)] = 11676,
  [SMALL_STATE(130)] = 11717,
  [SMALL_STATE(131)] = 11758,
  [SMALL_STATE(132)] = 11843,
  [SMALL_STATE(133)] = 11930,
  [SMALL_STATE(134)] = 11971,
  [SMALL_STATE(135)] = 12056,
  [SMALL_STATE(136)] = 12141,
  [SMALL_STATE(137)] = 12182,
  [SMALL_STATE(138)] = 12223,
  [SMALL_STATE(139)] = 12264,
  [SMALL_STATE(140)] = 12305,
  [SMALL_STATE(141)] = 12346,
  [SMALL_STATE(142)] = 12387,
  [SMALL_STATE(143)] = 12428,
  [SMALL_STATE(144)] = 12469,
  [SMALL_STATE(145)] = 12554,
  [SMALL_STATE(146)] = 12595,
  [SMALL_STATE(147)] = 12636,
  [SMALL_STATE(148)] = 12720,
  [SMALL_STATE(149)] = 12804,
  [SMALL_STATE(150)] = 12888,
  [SMALL_STATE(151)] = 12972,
  [SMALL_STATE(152)] = 13056,
  [SMALL_STATE(153)] = 13140,
  [SMALL_STATE(154)] = 13225,
  [SMALL_STATE(155)] = 13308,
  [SMALL_STATE(156)] = 13373,
  [SMALL_STATE(157)] = 13436,
  [SMALL_STATE(158)] = 13497,
  [SMALL_STATE(159)] = 13554,
  [SMALL_STATE(160)] = 13633,
  [SMALL_STATE(161)] = 13710,
  [SMALL_STATE(162)] = 13787,
  [SMALL_STATE(163)] = 13870,
  [SMALL_STATE(164)] = 13945,
  [SMALL_STATE(165)] = 14018,
  [SMALL_STATE(166)] = 14057,
  [SMALL_STATE(167)] = 14142,
  [SMALL_STATE(168)] = 14199,
  [SMALL_STATE(169)] = 14282,
  [SMALL_STATE(170)] = 14365,
  [SMALL_STATE(171)] = 14448,
  [SMALL_STATE(172)] = 14533,
  [SMALL_STATE(173)] = 14618,
  [SMALL_STATE(174)] = 14701,
  [SMALL_STATE(175)] = 14786,
  [SMALL_STATE(176)] = 14869,
  [SMALL_STATE(177)] = 14940,
  [SMALL_STATE(178)] = 15025,
  [SMALL_STATE(179)] = 15108,
  [SMALL_STATE(180)] = 15193,
  [SMALL_STATE(181)] = 15276,
  [SMALL_STATE(182)] = 15358,
  [SMALL_STATE(183)] = 15440,
  [SMALL_STATE(184)] = 15522,
  [SMALL_STATE(185)] = 15604,
  [SMALL_STATE(186)] = 15686,
  [SMALL_STATE(187)] = 15768,
  [SMALL_STATE(188)] = 15850,
  [SMALL_STATE(189)] = 15932,
  [SMALL_STATE(190)] = 16014,
  [SMALL_STATE(191)] = 16096,
  [SMALL_STATE(192)] = 16178,
  [SMALL_STATE(193)] = 16260,
  [SMALL_STATE(194)] = 16342,
  [SMALL_STATE(195)] = 16424,
  [SMALL_STATE(196)] = 16460,
  [SMALL_STATE(197)] = 16496,
  [SMALL_STATE(198)] = 16532,
  [SMALL_STATE(199)] = 16568,
  [SMALL_STATE(200)] = 16604,
  [SMALL_STATE(201)] = 16640,
  [SMALL_STATE(202)] = 16674,
  [SMALL_STATE(203)] = 16710,
  [SMALL_STATE(204)] = 16744,
  [SMALL_STATE(205)] = 16780,
  [SMALL_STATE(206)] = 16814,
  [SMALL_STATE(207)] = 16850,
  [SMALL_STATE(208)] = 16886,
  [SMALL_STATE(209)] = 16920,
  [SMALL_STATE(210)] = 16954,
  [SMALL_STATE(211)] = 16988,
  [SMALL_STATE(212)] = 17021,
  [SMALL_STATE(213)] = 17054,
  [SMALL_STATE(214)] = 17087,
  [SMALL_STATE(215)] = 17120,
  [SMALL_STATE(216)] = 17153,
  [SMALL_STATE(217)] = 17186,
  [SMALL_STATE(218)] = 17219,
  [SMALL_STATE(219)] = 17252,
  [SMALL_STATE(220)] = 17285,
  [SMALL_STATE(221)] = 17318,
  [SMALL_STATE(222)] = 17351,
  [SMALL_STATE(223)] = 17384,
  [SMALL_STATE(224)] = 17417,
  [SMALL_STATE(225)] = 17450,
  [SMALL_STATE(226)] = 17483,
  [SMALL_STATE(227)] = 17516,
  [SMALL_STATE(228)] = 17549,
  [SMALL_STATE(229)] = 17582,
  [SMALL_STATE(230)] = 17615,
  [SMALL_STATE(231)] = 17648,
  [SMALL_STATE(232)] = 17681,
  [SMALL_STATE(233)] = 17714,
  [SMALL_STATE(234)] = 17747,
  [SMALL_STATE(235)] = 17780,
  [SMALL_STATE(236)] = 17813,
  [SMALL_STATE(237)] = 17846,
  [SMALL_STATE(238)] = 17879,
  [SMALL_STATE(239)] = 17912,
  [SMALL_STATE(240)] = 17971,
  [SMALL_STATE(241)] = 18030,
  [SMALL_STATE(242)] = 18079,
  [SMALL_STATE(243)] = 18128,
  [SMALL_STATE(244)] = 18177,
  [SMALL_STATE(245)] = 18226,
  [SMALL_STATE(246)] = 18272,
  [SMALL_STATE(247)] = 18316,
  [SMALL_STATE(248)] = 18339,
  [SMALL_STATE(249)] = 18360,
  [SMALL_STATE(250)] = 18379,
  [SMALL_STATE(251)] = 18400,
  [SMALL_STATE(252)] = 18421,
  [SMALL_STATE(253)] = 18440,
  [SMALL_STATE(254)] = 18455,
  [SMALL_STATE(255)] = 18476,
  [SMALL_STATE(256)] = 18497,
  [SMALL_STATE(257)] = 18518,
  [SMALL_STATE(258)] = 18539,
  [SMALL_STATE(259)] = 18560,
  [SMALL_STATE(260)] = 18582,
  [SMALL_STATE(261)] = 18604,
  [SMALL_STATE(262)] = 18626,
  [SMALL_STATE(263)] = 18648,
  [SMALL_STATE(264)] = 18667,
  [SMALL_STATE(265)] = 18686,
  [SMALL_STATE(266)] = 18705,
  [SMALL_STATE(267)] = 18724,
  [SMALL_STATE(268)] = 18741,
  [SMALL_STATE(269)] = 18754,
  [SMALL_STATE(270)] = 18767,
  [SMALL_STATE(271)] = 18784,
  [SMALL_STATE(272)] = 18798,
  [SMALL_STATE(273)] = 18812,
  [SMALL_STATE(274)] = 18826,
  [SMALL_STATE(275)] = 18840,
  [SMALL_STATE(276)] = 18854,
  [SMALL_STATE(277)] = 18868,
  [SMALL_STATE(278)] = 18884,
  [SMALL_STATE(279)] = 18898,
  [SMALL_STATE(280)] = 18912,
  [SMALL_STATE(281)] = 18926,
  [SMALL_STATE(282)] = 18940,
  [SMALL_STATE(283)] = 18956,
  [SMALL_STATE(284)] = 18972,
  [SMALL_STATE(285)] = 18988,
  [SMALL_STATE(286)] = 19002,
  [SMALL_STATE(287)] = 19016,
  [SMALL_STATE(288)] = 19030,
  [SMALL_STATE(289)] = 19044,
  [SMALL_STATE(290)] = 19060,
  [SMALL_STATE(291)] = 19074,
  [SMALL_STATE(292)] = 19090,
  [SMALL_STATE(293)] = 19106,
  [SMALL_STATE(294)] = 19122,
  [SMALL_STATE(295)] = 19138,
  [SMALL_STATE(296)] = 19152,
  [SMALL_STATE(297)] = 19166,
  [SMALL_STATE(298)] = 19182,
  [SMALL_STATE(299)] = 19196,
  [SMALL_STATE(300)] = 19212,
  [SMALL_STATE(301)] = 19226,
  [SMALL_STATE(302)] = 19239,
  [SMALL_STATE(303)] = 19252,
  [SMALL_STATE(304)] = 19265,
  [SMALL_STATE(305)] = 19278,
  [SMALL_STATE(306)] = 19291,
  [SMALL_STATE(307)] = 19300,
  [SMALL_STATE(308)] = 19313,
  [SMALL_STATE(309)] = 19326,
  [SMALL_STATE(310)] = 19339,
  [SMALL_STATE(311)] = 19352,
  [SMALL_STATE(312)] = 19365,
  [SMALL_STATE(313)] = 19378,
  [SMALL_STATE(314)] = 19391,
  [SMALL_STATE(315)] = 19402,
  [SMALL_STATE(316)] = 19413,
  [SMALL_STATE(317)] = 19424,
  [SMALL_STATE(318)] = 19435,
  [SMALL_STATE(319)] = 19448,
  [SMALL_STATE(320)] = 19461,
  [SMALL_STATE(321)] = 19474,
  [SMALL_STATE(322)] = 19487,
  [SMALL_STATE(323)] = 19498,
  [SMALL_STATE(324)] = 19511,
  [SMALL_STATE(325)] = 19524,
  [SMALL_STATE(326)] = 19537,
  [SMALL_STATE(327)] = 19550,
  [SMALL_STATE(328)] = 19563,
  [SMALL_STATE(329)] = 19576,
  [SMALL_STATE(330)] = 19589,
  [SMALL_STATE(331)] = 19600,
  [SMALL_STATE(332)] = 19613,
  [SMALL_STATE(333)] = 19626,
  [SMALL_STATE(334)] = 19639,
  [SMALL_STATE(335)] = 19652,
  [SMALL_STATE(336)] = 19665,
  [SMALL_STATE(337)] = 19675,
  [SMALL_STATE(338)] = 19683,
  [SMALL_STATE(339)] = 19693,
  [SMALL_STATE(340)] = 19701,
  [SMALL_STATE(341)] = 19709,
  [SMALL_STATE(342)] = 19719,
  [SMALL_STATE(343)] = 19727,
  [SMALL_STATE(344)] = 19737,
  [SMALL_STATE(345)] = 19745,
  [SMALL_STATE(346)] = 19753,
  [SMALL_STATE(347)] = 19763,
  [SMALL_STATE(348)] = 19773,
  [SMALL_STATE(349)] = 19783,
  [SMALL_STATE(350)] = 19793,
  [SMALL_STATE(351)] = 19803,
  [SMALL_STATE(352)] = 19811,
  [SMALL_STATE(353)] = 19818,
  [SMALL_STATE(354)] = 19825,
  [SMALL_STATE(355)] = 19832,
  [SMALL_STATE(356)] = 19839,
  [SMALL_STATE(357)] = 19846,
  [SMALL_STATE(358)] = 19853,
  [SMALL_STATE(359)] = 19860,
  [SMALL_STATE(360)] = 19867,
  [SMALL_STATE(361)] = 19874,
  [SMALL_STATE(362)] = 19881,
  [SMALL_STATE(363)] = 19888,
  [SMALL_STATE(364)] = 19895,
  [SMALL_STATE(365)] = 19902,
  [SMALL_STATE(366)] = 19909,
  [SMALL_STATE(367)] = 19916,
  [SMALL_STATE(368)] = 19923,
  [SMALL_STATE(369)] = 19930,
  [SMALL_STATE(370)] = 19937,
  [SMALL_STATE(371)] = 19944,
  [SMALL_STATE(372)] = 19951,
  [SMALL_STATE(373)] = 19958,
  [SMALL_STATE(374)] = 19965,
  [SMALL_STATE(375)] = 19972,
  [SMALL_STATE(376)] = 19979,
  [SMALL_STATE(377)] = 19986,
  [SMALL_STATE(378)] = 19993,
  [SMALL_STATE(379)] = 20000,
  [SMALL_STATE(380)] = 20007,
  [SMALL_STATE(381)] = 20014,
  [SMALL_STATE(382)] = 20021,
  [SMALL_STATE(383)] = 20028,
  [SMALL_STATE(384)] = 20035,
  [SMALL_STATE(385)] = 20042,
};

static TSParseActionEntry ts_parse_actions[8464 / sizeof(TSParseActionEntry)];
_Static_assert(sizeof(ts_parse_actions) == 8464, "ts_parse_actions");

enum ts_external_scanner_symbol_identifiers {
  ts_external_token__string_start = 0,
  ts_external_token__string_content = 1,
  ts_external_token__string_end = 2,
};

static const TSSymbol ts_external_scanner_symbol_map[EXTERNAL_TOKEN_COUNT] = {
  [ts_external_token__string_start] = sym__string_start,
  [ts_external_token__string_content] = sym__string_content,
  [ts_external_token__string_end] = sym__string_end,
};

static const bool ts_external_scanner_states[5][EXTERNAL_TOKEN_COUNT] = {
  [1] = {
    [ts_external_token__string_start] = true,
    [ts_external_token__string_content] = true,
    [ts_external_token__string_end] = true,
  },
  [2] = {
    [ts_external_token__string_start] = true,
  },
  [3] = {
    [ts_external_token__string_end] = true,
  },
  [4] = {
    [ts_external_token__string_content] = true,
  },
};

#ifdef __cplusplus
extern "C" {
#endif
void *tree_sitter_jsonnet_external_scanner_create(void);
void tree_sitter_jsonnet_external_scanner_destroy(void *);
bool tree_sitter_jsonnet_external_scanner_scan(void *, TSLexer *, const bool *);
unsigned tree_sitter_jsonnet_external_scanner_serialize(void *, char *);
void tree_sitter_jsonnet_external_scanner_deserialize(void *, const char *, unsigned);

#ifdef TREE_SITTER_HIDE_SYMBOLS
#define TS_PUBLIC
#elif defined(_WIN32)
#define TS_PUBLIC __declspec(dllexport)
#else
#define TS_PUBLIC __attribute__((visibility("default")))
#endif

TS_PUBLIC const TSLanguage *tree_sitter_jsonnet(void) {
  static const TSLanguage language = {
    .version = LANGUAGE_VERSION,
    .symbol_count = SYMBOL_COUNT,
    .alias_count = ALIAS_COUNT,
    .token_count = TOKEN_COUNT,
    .external_token_count = EXTERNAL_TOKEN_COUNT,
    .state_count = STATE_COUNT,
    .large_state_count = LARGE_STATE_COUNT,
    .production_id_count = PRODUCTION_ID_COUNT,
    .field_count = FIELD_COUNT,
    .max_alias_sequence_length = MAX_ALIAS_SEQUENCE_LENGTH,
    .parse_table = &ts_parse_table[0][0],
    .small_parse_table = ts_small_parse_table,
    .small_parse_table_map = ts_small_parse_table_map,
    .parse_actions = ts_parse_actions,
    .symbol_names = ts_symbol_names,
    .field_names = ts_field_names,
    .field_map_slices = ts_field_map_slices,
    .field_map_entries = ts_field_map_entries,
    .symbol_metadata = ts_symbol_metadata,
    .public_symbol_map = ts_symbol_map,
    .alias_map = ts_non_terminal_alias_map,
    .alias_sequences = &ts_alias_sequences[0][0],
    .lex_modes = ts_lex_modes,
    .lex_fn = ts_lex,
    .keyword_lex_fn = ts_lex_keywords,
    .keyword_capture_token = sym__ident,
    .external_scanner = {
      &ts_external_scanner_states[0][0],
      ts_external_scanner_symbol_map,
      tree_sitter_jsonnet_external_scanner_create,
      tree_sitter_jsonnet_external_scanner_destroy,
      tree_sitter_jsonnet_external_scanner_scan,
      tree_sitter_jsonnet_external_scanner_serialize,
      tree_sitter_jsonnet_external_scanner_deserialize,
    },
    .primary_state_ids = ts_primary_state_ids,
  };
  return &language;
}
#ifdef __cplusplus
}
#endif

/* yked: the tables packed into tables.zst, in order; filled before first use (tools/grammars/pack.py) */
struct yked_table { void *data; unsigned long len; };
const struct yked_table yked_tables_jsonnet[] = {
  { ts_small_parse_table, sizeof ts_small_parse_table },
  { ts_parse_actions, sizeof ts_parse_actions },
};
const unsigned long yked_tables_jsonnet_count = 2;
