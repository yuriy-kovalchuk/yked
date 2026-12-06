#include "tree_sitter/parser.h"

#if defined(__GNUC__) || defined(__clang__)
#pragma GCC diagnostic ignored "-Wmissing-field-initializers"
#endif

#ifdef _MSC_VER
#pragma optimize("", off)
#elif defined(__clang__)
#pragma clang optimize off
#elif defined(__GNUC__)
#pragma GCC optimize ("O0")
#endif

#define LANGUAGE_VERSION 14
#define STATE_COUNT 11447
#define LARGE_STATE_COUNT 7159
#define SYMBOL_COUNT 377
#define ALIAS_COUNT 4
#define TOKEN_COUNT 165
#define EXTERNAL_TOKEN_COUNT 20
#define FIELD_COUNT 4
#define MAX_ALIAS_SEQUENCE_LENGTH 11
#define PRODUCTION_ID_COUNT 23

enum ts_symbol_identifiers {
  sym__alpha_identifier = 1,
  anon_sym_POUND_BANG = 2,
  aux_sym_shebang_line_token1 = 3,
  anon_sym_AT = 4,
  anon_sym_file = 5,
  anon_sym_COLON = 6,
  anon_sym_LBRACK = 7,
  anon_sym_RBRACK = 8,
  anon_sym_package = 9,
  anon_sym_import = 10,
  sym_wildcard_import = 11,
  anon_sym_as = 12,
  anon_sym_typealias = 13,
  anon_sym_EQ = 14,
  anon_sym_class = 15,
  anon_sym_fun = 16,
  anon_sym_interface = 17,
  anon_sym_enum = 18,
  anon_sym_LBRACE = 19,
  anon_sym_SEMI = 20,
  anon_sym_RBRACE = 21,
  anon_sym_LPAREN = 22,
  anon_sym_COMMA = 23,
  anon_sym_RPAREN = 24,
  anon_sym_val = 25,
  anon_sym_var = 26,
  anon_sym_suspend = 27,
  anon_sym_by = 28,
  anon_sym_QMARK_COLON = 29,
  anon_sym_LT = 30,
  anon_sym_GT = 31,
  anon_sym_where = 32,
  anon_sym_init = 33,
  anon_sym_companion = 34,
  anon_sym_object = 35,
  anon_sym_context = 36,
  anon_sym_DOT = 37,
  anon_sym_field = 38,
  anon_sym_get = 39,
  anon_sym_set = 40,
  anon_sym_constructor = 41,
  anon_sym_this = 42,
  anon_sym_super = 43,
  anon_sym_dynamic = 44,
  anon_sym_AMP = 45,
  sym_quest = 46,
  anon_sym_STAR = 47,
  anon_sym_DASH_GT = 48,
  sym_label = 49,
  anon_sym_for = 50,
  anon_sym_in = 51,
  anon_sym_while = 52,
  anon_sym_do = 53,
  anon_sym_DOT_DOT = 54,
  anon_sym_DOT_DOT_LT = 55,
  anon_sym_BANG = 56,
  anon_sym_AMP_AMP = 57,
  anon_sym_PIPE_PIPE = 58,
  anon_sym_data = 59,
  anon_sym_if = 60,
  anon_sym_else = 61,
  anon_sym_when = 62,
  anon_sym_try = 63,
  anon_sym_catch = 64,
  anon_sym_finally = 65,
  anon_sym_throw = 66,
  anon_sym_return = 67,
  anon_sym_continue = 68,
  anon_sym_break = 69,
  anon_sym_COLON_COLON = 70,
  anon_sym_PLUS_EQ = 71,
  anon_sym_DASH_EQ = 72,
  anon_sym_STAR_EQ = 73,
  anon_sym_SLASH_EQ = 74,
  anon_sym_PERCENT_EQ = 75,
  anon_sym_BANG_EQ = 76,
  anon_sym_BANG_EQ_EQ = 77,
  anon_sym_EQ_EQ = 78,
  anon_sym_EQ_EQ_EQ = 79,
  anon_sym_LT_EQ = 80,
  anon_sym_GT_EQ = 81,
  anon_sym_is = 82,
  anon_sym_PLUS = 83,
  anon_sym_DASH = 84,
  anon_sym_SLASH = 85,
  anon_sym_PERCENT = 86,
  anon_sym_as_QMARK = 87,
  anon_sym_PLUS_PLUS = 88,
  anon_sym_DASH_DASH = 89,
  anon_sym_BANG_BANG = 90,
  anon_sym_QMARK_DOT = 91,
  anon_sym_sealed = 92,
  anon_sym_annotation = 93,
  anon_sym_inner = 94,
  anon_sym_value = 95,
  anon_sym_override = 96,
  anon_sym_lateinit = 97,
  anon_sym_public = 98,
  anon_sym_private = 99,
  anon_sym_internal = 100,
  anon_sym_protected = 101,
  anon_sym_out = 102,
  anon_sym_tailrec = 103,
  anon_sym_operator = 104,
  anon_sym_infix = 105,
  anon_sym_inline = 106,
  anon_sym_external = 107,
  anon_sym_const = 108,
  anon_sym_abstract = 109,
  anon_sym_final = 110,
  anon_sym_open = 111,
  anon_sym_vararg = 112,
  anon_sym_noinline = 113,
  anon_sym_crossinline = 114,
  anon_sym_reified = 115,
  anon_sym_expect = 116,
  anon_sym_actual = 117,
  anon_sym_all = 118,
  anon_sym_property = 119,
  anon_sym_receiver = 120,
  anon_sym_param = 121,
  anon_sym_setparam = 122,
  anon_sym_delegate = 123,
  sym_line_comment = 124,
  sym_multiline_comment = 125,
  anon_sym_return_AT = 126,
  anon_sym_continue_AT = 127,
  anon_sym_break_AT = 128,
  anon_sym_this_AT = 129,
  anon_sym_super_AT = 130,
  anon_sym_AT2 = 131,
  sym_real_literal = 132,
  sym_integer_literal = 133,
  sym_hex_literal = 134,
  sym_bin_literal = 135,
  aux_sym_unsigned_literal_token1 = 136,
  aux_sym_long_literal_token1 = 137,
  anon_sym_true = 138,
  anon_sym_false = 139,
  anon_sym_SQUOTE = 140,
  aux_sym_character_literal_token1 = 141,
  sym_null_literal = 142,
  anon_sym_BSLASHu = 143,
  aux_sym__uni_character_literal_token1 = 144,
  sym__escaped_identifier = 145,
  sym__automatic_semicolon = 146,
  sym__string_start = 147,
  sym__string_end = 148,
  sym_string_content = 149,
  sym__primary_constructor_keyword = 150,
  sym__import_dot = 151,
  sym__interpolation_expression_start = 152,
  sym__interpolation_identifier_start = 153,
  sym__by_delegation_hint = 154,
  sym__primary_constructor_hint = 155,
  sym__callable_reference_quest = 156,
  sym__comment_continuation_hint = 157,
  sym__try_clause_hint = 158,
  sym__backing_field_hint = 159,
  sym__expression_end_hint = 160,
  sym__delegate_start_hint = 161,
  sym__delegate_end_hint = 162,
  sym__quoted_identifier = 163,
  sym__call_lambda_hint = 164,
  sym_source_file = 165,
  sym_shebang_line = 166,
  sym_file_annotation = 167,
  sym__file_annotation_body = 168,
  sym_package_header = 169,
  sym_package_modifiers = 170,
  sym_import_list = 171,
  sym_import_header = 172,
  sym_import_alias = 173,
  sym_type_alias = 174,
  sym_class_declaration = 175,
  sym_primary_constructor = 176,
  sym_class_body = 177,
  sym__class_parameters = 178,
  sym_binding_pattern_kind = 179,
  sym_class_parameter = 180,
  sym__delegation_specifiers = 181,
  sym_delegation_specifier = 182,
  sym_constructor_invocation = 183,
  sym__annotation_constructor_invocation = 184,
  sym__annotated_delegation_specifier = 185,
  sym_explicit_delegation = 186,
  sym__expression_no_trailing_lambda = 187,
  sym__elvis_expression_no_trailing_lambda = 188,
  sym__primary_expression_no_trailing_lambda = 189,
  sym_call_expression_no_trailing_lambda = 190,
  sym__call_suffix_no_trailing_lambda = 191,
  sym__generic_call_suffix_no_trailing_lambda = 192,
  sym_type_parameters = 193,
  sym_type_parameter = 194,
  sym_type_constraints = 195,
  sym_type_constraint = 196,
  sym__class_member_declarations = 197,
  sym_anonymous_initializer = 198,
  sym_companion_object = 199,
  sym_function_value_parameters = 200,
  sym__function_value_parameter = 201,
  sym_receiver_type = 202,
  sym_annotated_function_type_receiver = 203,
  sym_context_receiver = 204,
  sym_function_declaration = 205,
  sym_function_body = 206,
  sym_variable_declaration = 207,
  sym__name_based_destructuring_entry_expr = 208,
  sym__name_based_destructuring_entry = 209,
  sym__positional_destructuring_entry = 210,
  sym_property_declaration = 211,
  sym__property_accessors = 212,
  sym_backing_field = 213,
  sym_property_delegate = 214,
  sym_destructuring_declaration = 215,
  sym_getter = 216,
  sym_setter = 217,
  sym_parameter_with_optional_type = 218,
  sym_parameter = 219,
  sym_object_declaration = 220,
  sym_secondary_constructor = 221,
  sym_constructor_delegation_call = 222,
  sym_enum_class_body = 223,
  sym__enum_entries = 224,
  sym_enum_entry = 225,
  sym__type = 226,
  sym__type_reference = 227,
  sym__dynamic_type = 228,
  sym_not_nullable_type = 229,
  sym_nullable_type = 230,
  sym_user_type = 231,
  sym__simple_user_type = 232,
  sym_type_projection = 233,
  sym_type_projection_modifiers = 234,
  sym_function_type = 235,
  sym_function_type_parameters = 236,
  sym_parenthesized_type = 237,
  sym_parenthesized_user_type = 238,
  sym_statements = 239,
  sym__statement = 240,
  sym__annotated_statement = 241,
  aux_sym__statement_annotations = 242,
  sym__statement_annotation = 243,
  sym_control_structure_body = 244,
  sym__block = 245,
  sym_for_statement = 246,
  sym_while_statement = 247,
  sym_do_while_statement = 248,
  sym_assignment = 249,
  sym__expression = 250,
  sym_postfix_expression = 251,
  sym_call_expression = 252,
  sym__generic_call_expression = 253,
  sym_indexing_expression = 254,
  sym_navigation_expression = 255,
  sym_prefix_expression = 256,
  sym_as_expression = 257,
  sym_spread_expression = 258,
  sym_multiplicative_expression = 259,
  sym_additive_expression = 260,
  sym_range_expression = 261,
  sym_infix_expression = 262,
  sym_elvis_expression = 263,
  sym_check_expression = 264,
  sym_comparison_expression = 265,
  sym_equality_expression = 266,
  sym_conjunction_expression = 267,
  sym_disjunction_expression = 268,
  sym_indexing_suffix = 269,
  sym_navigation_suffix = 270,
  sym_call_suffix = 271,
  sym__generic_call_suffix = 272,
  sym_annotated_lambda = 273,
  sym_type_arguments = 274,
  sym_value_arguments = 275,
  sym_value_argument = 276,
  sym__primary_expression = 277,
  sym_parenthesized_expression = 278,
  sym_collection_literal = 279,
  sym_string_literal = 280,
  sym_lambda_literal = 281,
  sym__multi_variable_declaration_expr = 282,
  sym_multi_variable_declaration = 283,
  sym_lambda_parameters = 284,
  sym_anonymous_function = 285,
  sym__optionally_typed_parameter = 286,
  sym_object_literal = 287,
  sym_this_expression = 288,
  sym_super_expression = 289,
  sym_if_expression = 290,
  sym_when_subject = 291,
  sym__when_subject_variable = 292,
  sym_when_expression = 293,
  sym_when_entry = 294,
  sym_guard_condition = 295,
  sym_when_condition = 296,
  sym_range_test = 297,
  sym_type_test = 298,
  sym_try_expression = 299,
  sym_catch_block = 300,
  sym_finally_block = 301,
  sym_jump_expression = 302,
  sym__callable_reference_name = 303,
  sym_callable_reference = 304,
  sym__comparison_operator = 305,
  sym__postfix_unary_expression = 306,
  sym_directly_assignable_expression = 307,
  sym_modifiers = 308,
  sym_parameter_modifiers = 309,
  sym_type_modifiers = 310,
  sym__type_modifier = 311,
  sym_class_modifier = 312,
  sym_member_modifier = 313,
  sym_visibility_modifier = 314,
  sym_variance_modifier = 315,
  sym_type_parameter_modifiers = 316,
  sym_function_modifier = 317,
  sym_property_modifier = 318,
  sym_inheritance_modifier = 319,
  sym_parameter_modifier = 320,
  sym_reification_modifier = 321,
  sym_platform_modifier = 322,
  sym_annotation = 323,
  sym_use_site_target = 324,
  sym__use_site_target_name = 325,
  sym_non_file_annotation_target = 326,
  sym__unescaped_annotation = 327,
  sym_simple_identifier = 328,
  sym_identifier = 329,
  sym__import_identifier = 330,
  sym__return_at = 331,
  sym_unsigned_literal = 332,
  sym_long_literal = 333,
  sym_boolean_literal = 334,
  sym_character_literal = 335,
  sym_character_escape_seq = 336,
  sym__lexical_identifier = 337,
  sym__backtick_identifier = 338,
  aux_sym_source_file_repeat1 = 339,
  aux_sym_source_file_repeat2 = 340,
  aux_sym__file_annotation_body_repeat1 = 341,
  aux_sym_package_modifiers_repeat1 = 342,
  aux_sym_import_list_repeat1 = 343,
  aux_sym__class_parameters_repeat1 = 344,
  aux_sym__delegation_specifiers_repeat1 = 345,
  aux_sym__annotated_delegation_specifier_repeat1 = 346,
  aux_sym_type_parameters_repeat1 = 347,
  aux_sym_type_constraints_repeat1 = 348,
  aux_sym__class_member_declarations_repeat1 = 349,
  aux_sym_function_value_parameters_repeat1 = 350,
  aux_sym_context_receiver_repeat1 = 351,
  aux_sym__enum_entries_repeat1 = 352,
  aux_sym_nullable_type_repeat1 = 353,
  aux_sym_user_type_repeat1 = 354,
  aux_sym_type_projection_modifiers_repeat1 = 355,
  aux_sym_function_type_parameters_repeat1 = 356,
  aux_sym_statements_repeat1 = 357,
  aux_sym__statement_repeat1 = 358,
  aux_sym_indexing_suffix_repeat1 = 359,
  aux_sym_type_arguments_repeat1 = 360,
  aux_sym_value_arguments_repeat1 = 361,
  aux_sym_string_literal_repeat1 = 362,
  aux_sym__multi_variable_declaration_expr_repeat1 = 363,
  aux_sym__multi_variable_declaration_expr_repeat2 = 364,
  aux_sym_multi_variable_declaration_repeat1 = 365,
  aux_sym_lambda_parameters_repeat1 = 366,
  aux_sym_when_expression_repeat1 = 367,
  aux_sym_when_entry_repeat1 = 368,
  aux_sym_try_expression_repeat1 = 369,
  aux_sym__callable_reference_nullable_repeat1 = 370,
  aux_sym__postfix_unary_expression_repeat1 = 371,
  aux_sym_modifiers_repeat1 = 372,
  aux_sym_parameter_modifiers_repeat1 = 373,
  aux_sym_type_modifiers_repeat1 = 374,
  aux_sym_type_parameter_modifiers_repeat1 = 375,
  aux_sym_identifier_repeat1 = 376,
  alias_sym_interpolated_expression = 377,
  alias_sym_interpolated_identifier = 378,
  alias_sym_interpolation_expression_end = 379,
  alias_sym_type_identifier = 380,
};

static const char * const ts_symbol_names[] = {
  [ts_builtin_sym_end] = "end",
  [sym__alpha_identifier] = "_alpha_identifier",
  [anon_sym_POUND_BANG] = "#!",
  [aux_sym_shebang_line_token1] = "shebang_line_token1",
  [anon_sym_AT] = "@",
  [anon_sym_file] = "file",
  [anon_sym_COLON] = ":",
  [anon_sym_LBRACK] = "[",
  [anon_sym_RBRACK] = "]",
  [anon_sym_package] = "package",
  [anon_sym_import] = "import",
  [sym_wildcard_import] = "wildcard_import",
  [anon_sym_as] = "as",
  [anon_sym_typealias] = "typealias",
  [anon_sym_EQ] = "=",
  [anon_sym_class] = "class",
  [anon_sym_fun] = "fun",
  [anon_sym_interface] = "interface",
  [anon_sym_enum] = "enum",
  [anon_sym_LBRACE] = "{",
  [anon_sym_SEMI] = ";",
  [anon_sym_RBRACE] = "}",
  [anon_sym_LPAREN] = "(",
  [anon_sym_COMMA] = ",",
  [anon_sym_RPAREN] = ")",
  [anon_sym_val] = "val",
  [anon_sym_var] = "var",
  [anon_sym_suspend] = "suspend",
  [anon_sym_by] = "by",
  [anon_sym_QMARK_COLON] = "\?:",
  [anon_sym_LT] = "<",
  [anon_sym_GT] = ">",
  [anon_sym_where] = "where",
  [anon_sym_init] = "init",
  [anon_sym_companion] = "companion",
  [anon_sym_object] = "object",
  [anon_sym_context] = "context",
  [anon_sym_DOT] = ".",
  [anon_sym_field] = "field",
  [anon_sym_get] = "get",
  [anon_sym_set] = "set",
  [anon_sym_constructor] = "constructor",
  [anon_sym_this] = "this",
  [anon_sym_super] = "super",
  [anon_sym_dynamic] = "dynamic",
  [anon_sym_AMP] = "&",
  [sym_quest] = "quest",
  [anon_sym_STAR] = "*",
  [anon_sym_DASH_GT] = "->",
  [sym_label] = "label",
  [anon_sym_for] = "for",
  [anon_sym_in] = "in",
  [anon_sym_while] = "while",
  [anon_sym_do] = "do",
  [anon_sym_DOT_DOT] = "..",
  [anon_sym_DOT_DOT_LT] = "..<",
  [anon_sym_BANG] = "!",
  [anon_sym_AMP_AMP] = "&&",
  [anon_sym_PIPE_PIPE] = "||",
  [anon_sym_data] = "data",
  [anon_sym_if] = "if",
  [anon_sym_else] = "else",
  [anon_sym_when] = "when",
  [anon_sym_try] = "try",
  [anon_sym_catch] = "catch",
  [anon_sym_finally] = "finally",
  [anon_sym_throw] = "throw",
  [anon_sym_return] = "return",
  [anon_sym_continue] = "continue",
  [anon_sym_break] = "break",
  [anon_sym_COLON_COLON] = "::",
  [anon_sym_PLUS_EQ] = "+=",
  [anon_sym_DASH_EQ] = "-=",
  [anon_sym_STAR_EQ] = "*=",
  [anon_sym_SLASH_EQ] = "/=",
  [anon_sym_PERCENT_EQ] = "%=",
  [anon_sym_BANG_EQ] = "!=",
  [anon_sym_BANG_EQ_EQ] = "!==",
  [anon_sym_EQ_EQ] = "==",
  [anon_sym_EQ_EQ_EQ] = "===",
  [anon_sym_LT_EQ] = "<=",
  [anon_sym_GT_EQ] = ">=",
  [anon_sym_is] = "is",
  [anon_sym_PLUS] = "+",
  [anon_sym_DASH] = "-",
  [anon_sym_SLASH] = "/",
  [anon_sym_PERCENT] = "%",
  [anon_sym_as_QMARK] = "as\?",
  [anon_sym_PLUS_PLUS] = "++",
  [anon_sym_DASH_DASH] = "--",
  [anon_sym_BANG_BANG] = "!!",
  [anon_sym_QMARK_DOT] = "\?.",
  [anon_sym_sealed] = "sealed",
  [anon_sym_annotation] = "annotation",
  [anon_sym_inner] = "inner",
  [anon_sym_value] = "value",
  [anon_sym_override] = "override",
  [anon_sym_lateinit] = "lateinit",
  [anon_sym_public] = "public",
  [anon_sym_private] = "private",
  [anon_sym_internal] = "internal",
  [anon_sym_protected] = "protected",
  [anon_sym_out] = "out",
  [anon_sym_tailrec] = "tailrec",
  [anon_sym_operator] = "operator",
  [anon_sym_infix] = "infix",
  [anon_sym_inline] = "inline",
  [anon_sym_external] = "external",
  [anon_sym_const] = "const",
  [anon_sym_abstract] = "abstract",
  [anon_sym_final] = "final",
  [anon_sym_open] = "open",
  [anon_sym_vararg] = "vararg",
  [anon_sym_noinline] = "noinline",
  [anon_sym_crossinline] = "crossinline",
  [anon_sym_reified] = "reified",
  [anon_sym_expect] = "expect",
  [anon_sym_actual] = "actual",
  [anon_sym_all] = "all",
  [anon_sym_property] = "property",
  [anon_sym_receiver] = "receiver",
  [anon_sym_param] = "param",
  [anon_sym_setparam] = "setparam",
  [anon_sym_delegate] = "delegate",
  [sym_line_comment] = "line_comment",
  [sym_multiline_comment] = "multiline_comment",
  [anon_sym_return_AT] = "return@",
  [anon_sym_continue_AT] = "continue@",
  [anon_sym_break_AT] = "break@",
  [anon_sym_this_AT] = "this@",
  [anon_sym_super_AT] = "super@",
  [anon_sym_AT2] = "@",
  [sym_real_literal] = "real_literal",
  [sym_integer_literal] = "integer_literal",
  [sym_hex_literal] = "hex_literal",
  [sym_bin_literal] = "bin_literal",
  [aux_sym_unsigned_literal_token1] = "unsigned_literal_token1",
  [aux_sym_long_literal_token1] = "long_literal_token1",
  [anon_sym_true] = "true",
  [anon_sym_false] = "false",
  [anon_sym_SQUOTE] = "'",
  [aux_sym_character_literal_token1] = "character_literal_token1",
  [sym_null_literal] = "null_literal",
  [anon_sym_BSLASHu] = "\\u",
  [aux_sym__uni_character_literal_token1] = "_uni_character_literal_token1",
  [sym__escaped_identifier] = "_escaped_identifier",
  [sym__automatic_semicolon] = "_automatic_semicolon",
  [sym__string_start] = "_string_start",
  [sym__string_end] = "_string_end",
  [sym_string_content] = "string_content",
  [sym__primary_constructor_keyword] = "_primary_constructor_keyword",
  [sym__import_dot] = "_import_dot",
  [sym__interpolation_expression_start] = "interpolation_expression_start",
  [sym__interpolation_identifier_start] = "interpolation_identifier_start",
  [sym__by_delegation_hint] = "_by_delegation_hint",
  [sym__primary_constructor_hint] = "_primary_constructor_hint",
  [sym__callable_reference_quest] = "quest",
  [sym__comment_continuation_hint] = "_comment_continuation_hint",
  [sym__try_clause_hint] = "_try_clause_hint",
  [sym__backing_field_hint] = "_backing_field_hint",
  [sym__expression_end_hint] = "_expression_end_hint",
  [sym__delegate_start_hint] = "_delegate_start_hint",
  [sym__delegate_end_hint] = "_delegate_end_hint",
  [sym__quoted_identifier] = "_quoted_identifier",
  [sym__call_lambda_hint] = "_call_lambda_hint",
  [sym_source_file] = "source_file",
  [sym_shebang_line] = "shebang_line",
  [sym_file_annotation] = "file_annotation",
  [sym__file_annotation_body] = "_file_annotation_body",
  [sym_package_header] = "package_header",
  [sym_package_modifiers] = "modifiers",
  [sym_import_list] = "import_list",
  [sym_import_header] = "import_header",
  [sym_import_alias] = "import_alias",
  [sym_type_alias] = "type_alias",
  [sym_class_declaration] = "class_declaration",
  [sym_primary_constructor] = "primary_constructor",
  [sym_class_body] = "class_body",
  [sym__class_parameters] = "_class_parameters",
  [sym_binding_pattern_kind] = "binding_pattern_kind",
  [sym_class_parameter] = "class_parameter",
  [sym__delegation_specifiers] = "_delegation_specifiers",
  [sym_delegation_specifier] = "delegation_specifier",
  [sym_constructor_invocation] = "constructor_invocation",
  [sym__annotation_constructor_invocation] = "constructor_invocation",
  [sym__annotated_delegation_specifier] = "_annotated_delegation_specifier",
  [sym_explicit_delegation] = "explicit_delegation",
  [sym__expression_no_trailing_lambda] = "_expression_no_trailing_lambda",
  [sym__elvis_expression_no_trailing_lambda] = "elvis_expression",
  [sym__primary_expression_no_trailing_lambda] = "_primary_expression_no_trailing_lambda",
  [sym_call_expression_no_trailing_lambda] = "call_expression",
  [sym__call_suffix_no_trailing_lambda] = "call_suffix",
  [sym__generic_call_suffix_no_trailing_lambda] = "call_suffix",
  [sym_type_parameters] = "type_parameters",
  [sym_type_parameter] = "type_parameter",
  [sym_type_constraints] = "type_constraints",
  [sym_type_constraint] = "type_constraint",
  [sym__class_member_declarations] = "_class_member_declarations",
  [sym_anonymous_initializer] = "anonymous_initializer",
  [sym_companion_object] = "companion_object",
  [sym_function_value_parameters] = "function_value_parameters",
  [sym__function_value_parameter] = "_function_value_parameter",
  [sym_receiver_type] = "receiver_type",
  [sym_annotated_function_type_receiver] = "receiver_type",
  [sym_context_receiver] = "context_receiver",
  [sym_function_declaration] = "function_declaration",
  [sym_function_body] = "function_body",
  [sym_variable_declaration] = "variable_declaration",
  [sym__name_based_destructuring_entry_expr] = "variable_declaration",
  [sym__name_based_destructuring_entry] = "variable_declaration",
  [sym__positional_destructuring_entry] = "variable_declaration",
  [sym_property_declaration] = "property_declaration",
  [sym__property_accessors] = "_property_accessors",
  [sym_backing_field] = "backing_field",
  [sym_property_delegate] = "property_delegate",
  [sym_destructuring_declaration] = "destructuring_declaration",
  [sym_getter] = "getter",
  [sym_setter] = "setter",
  [sym_parameter_with_optional_type] = "parameter_with_optional_type",
  [sym_parameter] = "parameter",
  [sym_object_declaration] = "object_declaration",
  [sym_secondary_constructor] = "secondary_constructor",
  [sym_constructor_delegation_call] = "constructor_delegation_call",
  [sym_enum_class_body] = "enum_class_body",
  [sym__enum_entries] = "_enum_entries",
  [sym_enum_entry] = "enum_entry",
  [sym__type] = "_type",
  [sym__type_reference] = "_type_reference",
  [sym__dynamic_type] = "_dynamic_type",
  [sym_not_nullable_type] = "not_nullable_type",
  [sym_nullable_type] = "nullable_type",
  [sym_user_type] = "user_type",
  [sym__simple_user_type] = "_simple_user_type",
  [sym_type_projection] = "type_projection",
  [sym_type_projection_modifiers] = "type_projection_modifiers",
  [sym_function_type] = "function_type",
  [sym_function_type_parameters] = "function_type_parameters",
  [sym_parenthesized_type] = "parenthesized_type",
  [sym_parenthesized_user_type] = "parenthesized_user_type",
  [sym_statements] = "statements",
  [sym__statement] = "_statement",
  [sym__annotated_statement] = "annotated_expression",
  [aux_sym__statement_annotations] = "_statement_annotations",
  [sym__statement_annotation] = "annotation",
  [sym_control_structure_body] = "control_structure_body",
  [sym__block] = "_block",
  [sym_for_statement] = "for_statement",
  [sym_while_statement] = "while_statement",
  [sym_do_while_statement] = "do_while_statement",
  [sym_assignment] = "assignment",
  [sym__expression] = "_expression",
  [sym_postfix_expression] = "postfix_expression",
  [sym_call_expression] = "call_expression",
  [sym__generic_call_expression] = "call_expression",
  [sym_indexing_expression] = "indexing_expression",
  [sym_navigation_expression] = "navigation_expression",
  [sym_prefix_expression] = "prefix_expression",
  [sym_as_expression] = "as_expression",
  [sym_spread_expression] = "spread_expression",
  [sym_multiplicative_expression] = "multiplicative_expression",
  [sym_additive_expression] = "additive_expression",
  [sym_range_expression] = "range_expression",
  [sym_infix_expression] = "infix_expression",
  [sym_elvis_expression] = "elvis_expression",
  [sym_check_expression] = "check_expression",
  [sym_comparison_expression] = "comparison_expression",
  [sym_equality_expression] = "equality_expression",
  [sym_conjunction_expression] = "conjunction_expression",
  [sym_disjunction_expression] = "disjunction_expression",
  [sym_indexing_suffix] = "indexing_suffix",
  [sym_navigation_suffix] = "navigation_suffix",
  [sym_call_suffix] = "call_suffix",
  [sym__generic_call_suffix] = "call_suffix",
  [sym_annotated_lambda] = "annotated_lambda",
  [sym_type_arguments] = "type_arguments",
  [sym_value_arguments] = "value_arguments",
  [sym_value_argument] = "value_argument",
  [sym__primary_expression] = "_primary_expression",
  [sym_parenthesized_expression] = "parenthesized_expression",
  [sym_collection_literal] = "collection_literal",
  [sym_string_literal] = "string_literal",
  [sym_lambda_literal] = "lambda_literal",
  [sym__multi_variable_declaration_expr] = "multi_variable_declaration",
  [sym_multi_variable_declaration] = "multi_variable_declaration",
  [sym_lambda_parameters] = "lambda_parameters",
  [sym_anonymous_function] = "anonymous_function",
  [sym__optionally_typed_parameter] = "parameter",
  [sym_object_literal] = "object_literal",
  [sym_this_expression] = "this_expression",
  [sym_super_expression] = "super_expression",
  [sym_if_expression] = "if_expression",
  [sym_when_subject] = "when_subject",
  [sym__when_subject_variable] = "_when_subject_variable",
  [sym_when_expression] = "when_expression",
  [sym_when_entry] = "when_entry",
  [sym_guard_condition] = "guard_condition",
  [sym_when_condition] = "when_condition",
  [sym_range_test] = "range_test",
  [sym_type_test] = "type_test",
  [sym_try_expression] = "try_expression",
  [sym_catch_block] = "catch_block",
  [sym_finally_block] = "finally_block",
  [sym_jump_expression] = "jump_expression",
  [sym__callable_reference_name] = "_callable_reference_name",
  [sym_callable_reference] = "callable_reference",
  [sym__comparison_operator] = "_comparison_operator",
  [sym__postfix_unary_expression] = "_postfix_unary_expression",
  [sym_directly_assignable_expression] = "directly_assignable_expression",
  [sym_modifiers] = "modifiers",
  [sym_parameter_modifiers] = "parameter_modifiers",
  [sym_type_modifiers] = "type_modifiers",
  [sym__type_modifier] = "_type_modifier",
  [sym_class_modifier] = "class_modifier",
  [sym_member_modifier] = "member_modifier",
  [sym_visibility_modifier] = "visibility_modifier",
  [sym_variance_modifier] = "variance_modifier",
  [sym_type_parameter_modifiers] = "type_parameter_modifiers",
  [sym_function_modifier] = "function_modifier",
  [sym_property_modifier] = "property_modifier",
  [sym_inheritance_modifier] = "inheritance_modifier",
  [sym_parameter_modifier] = "parameter_modifier",
  [sym_reification_modifier] = "reification_modifier",
  [sym_platform_modifier] = "platform_modifier",
  [sym_annotation] = "annotation",
  [sym_use_site_target] = "use_site_target",
  [sym__use_site_target_name] = "_use_site_target_name",
  [sym_non_file_annotation_target] = "use_site_target",
  [sym__unescaped_annotation] = "_unescaped_annotation",
  [sym_simple_identifier] = "simple_identifier",
  [sym_identifier] = "identifier",
  [sym__import_identifier] = "_import_identifier",
  [sym__return_at] = "_return_at",
  [sym_unsigned_literal] = "unsigned_literal",
  [sym_long_literal] = "long_literal",
  [sym_boolean_literal] = "boolean_literal",
  [sym_character_literal] = "character_literal",
  [sym_character_escape_seq] = "character_escape_seq",
  [sym__lexical_identifier] = "_lexical_identifier",
  [sym__backtick_identifier] = "_backtick_identifier",
  [aux_sym_source_file_repeat1] = "source_file_repeat1",
  [aux_sym_source_file_repeat2] = "source_file_repeat2",
  [aux_sym__file_annotation_body_repeat1] = "_file_annotation_body_repeat1",
  [aux_sym_package_modifiers_repeat1] = "package_modifiers_repeat1",
  [aux_sym_import_list_repeat1] = "import_list_repeat1",
  [aux_sym__class_parameters_repeat1] = "_class_parameters_repeat1",
  [aux_sym__delegation_specifiers_repeat1] = "_delegation_specifiers_repeat1",
  [aux_sym__annotated_delegation_specifier_repeat1] = "_annotated_delegation_specifier_repeat1",
  [aux_sym_type_parameters_repeat1] = "type_parameters_repeat1",
  [aux_sym_type_constraints_repeat1] = "type_constraints_repeat1",
  [aux_sym__class_member_declarations_repeat1] = "_class_member_declarations_repeat1",
  [aux_sym_function_value_parameters_repeat1] = "function_value_parameters_repeat1",
  [aux_sym_context_receiver_repeat1] = "context_receiver_repeat1",
  [aux_sym__enum_entries_repeat1] = "_enum_entries_repeat1",
  [aux_sym_nullable_type_repeat1] = "nullable_type_repeat1",
  [aux_sym_user_type_repeat1] = "user_type_repeat1",
  [aux_sym_type_projection_modifiers_repeat1] = "type_projection_modifiers_repeat1",
  [aux_sym_function_type_parameters_repeat1] = "function_type_parameters_repeat1",
  [aux_sym_statements_repeat1] = "statements_repeat1",
  [aux_sym__statement_repeat1] = "_statement_repeat1",
  [aux_sym_indexing_suffix_repeat1] = "indexing_suffix_repeat1",
  [aux_sym_type_arguments_repeat1] = "type_arguments_repeat1",
  [aux_sym_value_arguments_repeat1] = "value_arguments_repeat1",
  [aux_sym_string_literal_repeat1] = "string_literal_repeat1",
  [aux_sym__multi_variable_declaration_expr_repeat1] = "_multi_variable_declaration_expr_repeat1",
  [aux_sym__multi_variable_declaration_expr_repeat2] = "_multi_variable_declaration_expr_repeat2",
  [aux_sym_multi_variable_declaration_repeat1] = "multi_variable_declaration_repeat1",
  [aux_sym_lambda_parameters_repeat1] = "lambda_parameters_repeat1",
  [aux_sym_when_expression_repeat1] = "when_expression_repeat1",
  [aux_sym_when_entry_repeat1] = "when_entry_repeat1",
  [aux_sym_try_expression_repeat1] = "try_expression_repeat1",
  [aux_sym__callable_reference_nullable_repeat1] = "_callable_reference_nullable_repeat1",
  [aux_sym__postfix_unary_expression_repeat1] = "_postfix_unary_expression_repeat1",
  [aux_sym_modifiers_repeat1] = "modifiers_repeat1",
  [aux_sym_parameter_modifiers_repeat1] = "parameter_modifiers_repeat1",
  [aux_sym_type_modifiers_repeat1] = "type_modifiers_repeat1",
  [aux_sym_type_parameter_modifiers_repeat1] = "type_parameter_modifiers_repeat1",
  [aux_sym_identifier_repeat1] = "identifier_repeat1",
  [alias_sym_interpolated_expression] = "interpolated_expression",
  [alias_sym_interpolated_identifier] = "interpolated_identifier",
  [alias_sym_interpolation_expression_end] = "interpolation_expression_end",
  [alias_sym_type_identifier] = "type_identifier",
};

static const TSSymbol ts_symbol_map[] = {
  [ts_builtin_sym_end] = ts_builtin_sym_end,
  [sym__alpha_identifier] = sym__alpha_identifier,
  [anon_sym_POUND_BANG] = anon_sym_POUND_BANG,
  [aux_sym_shebang_line_token1] = aux_sym_shebang_line_token1,
  [anon_sym_AT] = anon_sym_AT,
  [anon_sym_file] = anon_sym_file,
  [anon_sym_COLON] = anon_sym_COLON,
  [anon_sym_LBRACK] = anon_sym_LBRACK,
  [anon_sym_RBRACK] = anon_sym_RBRACK,
  [anon_sym_package] = anon_sym_package,
  [anon_sym_import] = anon_sym_import,
  [sym_wildcard_import] = sym_wildcard_import,
  [anon_sym_as] = anon_sym_as,
  [anon_sym_typealias] = anon_sym_typealias,
  [anon_sym_EQ] = anon_sym_EQ,
  [anon_sym_class] = anon_sym_class,
  [anon_sym_fun] = anon_sym_fun,
  [anon_sym_interface] = anon_sym_interface,
  [anon_sym_enum] = anon_sym_enum,
  [anon_sym_LBRACE] = anon_sym_LBRACE,
  [anon_sym_SEMI] = anon_sym_SEMI,
  [anon_sym_RBRACE] = anon_sym_RBRACE,
  [anon_sym_LPAREN] = anon_sym_LPAREN,
  [anon_sym_COMMA] = anon_sym_COMMA,
  [anon_sym_RPAREN] = anon_sym_RPAREN,
  [anon_sym_val] = anon_sym_val,
  [anon_sym_var] = anon_sym_var,
  [anon_sym_suspend] = anon_sym_suspend,
  [anon_sym_by] = anon_sym_by,
  [anon_sym_QMARK_COLON] = anon_sym_QMARK_COLON,
  [anon_sym_LT] = anon_sym_LT,
  [anon_sym_GT] = anon_sym_GT,
  [anon_sym_where] = anon_sym_where,
  [anon_sym_init] = anon_sym_init,
  [anon_sym_companion] = anon_sym_companion,
  [anon_sym_object] = anon_sym_object,
  [anon_sym_context] = anon_sym_context,
  [anon_sym_DOT] = anon_sym_DOT,
  [anon_sym_field] = anon_sym_field,
  [anon_sym_get] = anon_sym_get,
  [anon_sym_set] = anon_sym_set,
  [anon_sym_constructor] = anon_sym_constructor,
  [anon_sym_this] = anon_sym_this,
  [anon_sym_super] = anon_sym_super,
  [anon_sym_dynamic] = anon_sym_dynamic,
  [anon_sym_AMP] = anon_sym_AMP,
  [sym_quest] = sym_quest,
  [anon_sym_STAR] = anon_sym_STAR,
  [anon_sym_DASH_GT] = anon_sym_DASH_GT,
  [sym_label] = sym_label,
  [anon_sym_for] = anon_sym_for,
  [anon_sym_in] = anon_sym_in,
  [anon_sym_while] = anon_sym_while,
  [anon_sym_do] = anon_sym_do,
  [anon_sym_DOT_DOT] = anon_sym_DOT_DOT,
  [anon_sym_DOT_DOT_LT] = anon_sym_DOT_DOT_LT,
  [anon_sym_BANG] = anon_sym_BANG,
  [anon_sym_AMP_AMP] = anon_sym_AMP_AMP,
  [anon_sym_PIPE_PIPE] = anon_sym_PIPE_PIPE,
  [anon_sym_data] = anon_sym_data,
  [anon_sym_if] = anon_sym_if,
  [anon_sym_else] = anon_sym_else,
  [anon_sym_when] = anon_sym_when,
  [anon_sym_try] = anon_sym_try,
  [anon_sym_catch] = anon_sym_catch,
  [anon_sym_finally] = anon_sym_finally,
  [anon_sym_throw] = anon_sym_throw,
  [anon_sym_return] = anon_sym_return,
  [anon_sym_continue] = anon_sym_continue,
  [anon_sym_break] = anon_sym_break,
  [anon_sym_COLON_COLON] = anon_sym_COLON_COLON,
  [anon_sym_PLUS_EQ] = anon_sym_PLUS_EQ,
  [anon_sym_DASH_EQ] = anon_sym_DASH_EQ,
  [anon_sym_STAR_EQ] = anon_sym_STAR_EQ,
  [anon_sym_SLASH_EQ] = anon_sym_SLASH_EQ,
  [anon_sym_PERCENT_EQ] = anon_sym_PERCENT_EQ,
  [anon_sym_BANG_EQ] = anon_sym_BANG_EQ,
  [anon_sym_BANG_EQ_EQ] = anon_sym_BANG_EQ_EQ,
  [anon_sym_EQ_EQ] = anon_sym_EQ_EQ,
  [anon_sym_EQ_EQ_EQ] = anon_sym_EQ_EQ_EQ,
  [anon_sym_LT_EQ] = anon_sym_LT_EQ,
  [anon_sym_GT_EQ] = anon_sym_GT_EQ,
  [anon_sym_is] = anon_sym_is,
  [anon_sym_PLUS] = anon_sym_PLUS,
  [anon_sym_DASH] = anon_sym_DASH,
  [anon_sym_SLASH] = anon_sym_SLASH,
  [anon_sym_PERCENT] = anon_sym_PERCENT,
  [anon_sym_as_QMARK] = anon_sym_as_QMARK,
  [anon_sym_PLUS_PLUS] = anon_sym_PLUS_PLUS,
  [anon_sym_DASH_DASH] = anon_sym_DASH_DASH,
  [anon_sym_BANG_BANG] = anon_sym_BANG_BANG,
  [anon_sym_QMARK_DOT] = anon_sym_QMARK_DOT,
  [anon_sym_sealed] = anon_sym_sealed,
  [anon_sym_annotation] = anon_sym_annotation,
  [anon_sym_inner] = anon_sym_inner,
  [anon_sym_value] = anon_sym_value,
  [anon_sym_override] = anon_sym_override,
  [anon_sym_lateinit] = anon_sym_lateinit,
  [anon_sym_public] = anon_sym_public,
  [anon_sym_private] = anon_sym_private,
  [anon_sym_internal] = anon_sym_internal,
  [anon_sym_protected] = anon_sym_protected,
  [anon_sym_out] = anon_sym_out,
  [anon_sym_tailrec] = anon_sym_tailrec,
  [anon_sym_operator] = anon_sym_operator,
  [anon_sym_infix] = anon_sym_infix,
  [anon_sym_inline] = anon_sym_inline,
  [anon_sym_external] = anon_sym_external,
  [anon_sym_const] = anon_sym_const,
  [anon_sym_abstract] = anon_sym_abstract,
  [anon_sym_final] = anon_sym_final,
  [anon_sym_open] = anon_sym_open,
  [anon_sym_vararg] = anon_sym_vararg,
  [anon_sym_noinline] = anon_sym_noinline,
  [anon_sym_crossinline] = anon_sym_crossinline,
  [anon_sym_reified] = anon_sym_reified,
  [anon_sym_expect] = anon_sym_expect,
  [anon_sym_actual] = anon_sym_actual,
  [anon_sym_all] = anon_sym_all,
  [anon_sym_property] = anon_sym_property,
  [anon_sym_receiver] = anon_sym_receiver,
  [anon_sym_param] = anon_sym_param,
  [anon_sym_setparam] = anon_sym_setparam,
  [anon_sym_delegate] = anon_sym_delegate,
  [sym_line_comment] = sym_line_comment,
  [sym_multiline_comment] = sym_multiline_comment,
  [anon_sym_return_AT] = anon_sym_return_AT,
  [anon_sym_continue_AT] = anon_sym_continue_AT,
  [anon_sym_break_AT] = anon_sym_break_AT,
  [anon_sym_this_AT] = anon_sym_this_AT,
  [anon_sym_super_AT] = anon_sym_super_AT,
  [anon_sym_AT2] = anon_sym_AT,
  [sym_real_literal] = sym_real_literal,
  [sym_integer_literal] = sym_integer_literal,
  [sym_hex_literal] = sym_hex_literal,
  [sym_bin_literal] = sym_bin_literal,
  [aux_sym_unsigned_literal_token1] = aux_sym_unsigned_literal_token1,
  [aux_sym_long_literal_token1] = aux_sym_long_literal_token1,
  [anon_sym_true] = anon_sym_true,
  [anon_sym_false] = anon_sym_false,
  [anon_sym_SQUOTE] = anon_sym_SQUOTE,
  [aux_sym_character_literal_token1] = aux_sym_character_literal_token1,
  [sym_null_literal] = sym_null_literal,
  [anon_sym_BSLASHu] = anon_sym_BSLASHu,
  [aux_sym__uni_character_literal_token1] = aux_sym__uni_character_literal_token1,
  [sym__escaped_identifier] = sym__escaped_identifier,
  [sym__automatic_semicolon] = sym__automatic_semicolon,
  [sym__string_start] = sym__string_start,
  [sym__string_end] = sym__string_end,
  [sym_string_content] = sym_string_content,
  [sym__primary_constructor_keyword] = sym__primary_constructor_keyword,
  [sym__import_dot] = sym__import_dot,
  [sym__interpolation_expression_start] = sym__interpolation_expression_start,
  [sym__interpolation_identifier_start] = sym__interpolation_identifier_start,
  [sym__by_delegation_hint] = sym__by_delegation_hint,
  [sym__primary_constructor_hint] = sym__primary_constructor_hint,
  [sym__callable_reference_quest] = sym_quest,
  [sym__comment_continuation_hint] = sym__comment_continuation_hint,
  [sym__try_clause_hint] = sym__try_clause_hint,
  [sym__backing_field_hint] = sym__backing_field_hint,
  [sym__expression_end_hint] = sym__expression_end_hint,
  [sym__delegate_start_hint] = sym__delegate_start_hint,
  [sym__delegate_end_hint] = sym__delegate_end_hint,
  [sym__quoted_identifier] = sym__quoted_identifier,
  [sym__call_lambda_hint] = sym__call_lambda_hint,
  [sym_source_file] = sym_source_file,
  [sym_shebang_line] = sym_shebang_line,
  [sym_file_annotation] = sym_file_annotation,
  [sym__file_annotation_body] = sym__file_annotation_body,
  [sym_package_header] = sym_package_header,
  [sym_package_modifiers] = sym_modifiers,
  [sym_import_list] = sym_import_list,
  [sym_import_header] = sym_import_header,
  [sym_import_alias] = sym_import_alias,
  [sym_type_alias] = sym_type_alias,
  [sym_class_declaration] = sym_class_declaration,
  [sym_primary_constructor] = sym_primary_constructor,
  [sym_class_body] = sym_class_body,
  [sym__class_parameters] = sym__class_parameters,
  [sym_binding_pattern_kind] = sym_binding_pattern_kind,
  [sym_class_parameter] = sym_class_parameter,
  [sym__delegation_specifiers] = sym__delegation_specifiers,
  [sym_delegation_specifier] = sym_delegation_specifier,
  [sym_constructor_invocation] = sym_constructor_invocation,
  [sym__annotation_constructor_invocation] = sym_constructor_invocation,
  [sym__annotated_delegation_specifier] = sym__annotated_delegation_specifier,
  [sym_explicit_delegation] = sym_explicit_delegation,
  [sym__expression_no_trailing_lambda] = sym__expression_no_trailing_lambda,
  [sym__elvis_expression_no_trailing_lambda] = sym_elvis_expression,
  [sym__primary_expression_no_trailing_lambda] = sym__primary_expression_no_trailing_lambda,
  [sym_call_expression_no_trailing_lambda] = sym_call_expression,
  [sym__call_suffix_no_trailing_lambda] = sym_call_suffix,
  [sym__generic_call_suffix_no_trailing_lambda] = sym_call_suffix,
  [sym_type_parameters] = sym_type_parameters,
  [sym_type_parameter] = sym_type_parameter,
  [sym_type_constraints] = sym_type_constraints,
  [sym_type_constraint] = sym_type_constraint,
  [sym__class_member_declarations] = sym__class_member_declarations,
  [sym_anonymous_initializer] = sym_anonymous_initializer,
  [sym_companion_object] = sym_companion_object,
  [sym_function_value_parameters] = sym_function_value_parameters,
  [sym__function_value_parameter] = sym__function_value_parameter,
  [sym_receiver_type] = sym_receiver_type,
  [sym_annotated_function_type_receiver] = sym_receiver_type,
  [sym_context_receiver] = sym_context_receiver,
  [sym_function_declaration] = sym_function_declaration,
  [sym_function_body] = sym_function_body,
  [sym_variable_declaration] = sym_variable_declaration,
  [sym__name_based_destructuring_entry_expr] = sym_variable_declaration,
  [sym__name_based_destructuring_entry] = sym_variable_declaration,
  [sym__positional_destructuring_entry] = sym_variable_declaration,
  [sym_property_declaration] = sym_property_declaration,
  [sym__property_accessors] = sym__property_accessors,
  [sym_backing_field] = sym_backing_field,
  [sym_property_delegate] = sym_property_delegate,
  [sym_destructuring_declaration] = sym_destructuring_declaration,
  [sym_getter] = sym_getter,
  [sym_setter] = sym_setter,
  [sym_parameter_with_optional_type] = sym_parameter_with_optional_type,
  [sym_parameter] = sym_parameter,
  [sym_object_declaration] = sym_object_declaration,
  [sym_secondary_constructor] = sym_secondary_constructor,
  [sym_constructor_delegation_call] = sym_constructor_delegation_call,
  [sym_enum_class_body] = sym_enum_class_body,
  [sym__enum_entries] = sym__enum_entries,
  [sym_enum_entry] = sym_enum_entry,
  [sym__type] = sym__type,
  [sym__type_reference] = sym__type_reference,
  [sym__dynamic_type] = sym__dynamic_type,
  [sym_not_nullable_type] = sym_not_nullable_type,
  [sym_nullable_type] = sym_nullable_type,
  [sym_user_type] = sym_user_type,
  [sym__simple_user_type] = sym__simple_user_type,
  [sym_type_projection] = sym_type_projection,
  [sym_type_projection_modifiers] = sym_type_projection_modifiers,
  [sym_function_type] = sym_function_type,
  [sym_function_type_parameters] = sym_function_type_parameters,
  [sym_parenthesized_type] = sym_parenthesized_type,
  [sym_parenthesized_user_type] = sym_parenthesized_user_type,
  [sym_statements] = sym_statements,
  [sym__statement] = sym__statement,
  [sym__annotated_statement] = sym__annotated_statement,
  [aux_sym__statement_annotations] = aux_sym__statement_annotations,
  [sym__statement_annotation] = sym_annotation,
  [sym_control_structure_body] = sym_control_structure_body,
  [sym__block] = sym__block,
  [sym_for_statement] = sym_for_statement,
  [sym_while_statement] = sym_while_statement,
  [sym_do_while_statement] = sym_do_while_statement,
  [sym_assignment] = sym_assignment,
  [sym__expression] = sym__expression,
  [sym_postfix_expression] = sym_postfix_expression,
  [sym_call_expression] = sym_call_expression,
  [sym__generic_call_expression] = sym_call_expression,
  [sym_indexing_expression] = sym_indexing_expression,
  [sym_navigation_expression] = sym_navigation_expression,
  [sym_prefix_expression] = sym_prefix_expression,
  [sym_as_expression] = sym_as_expression,
  [sym_spread_expression] = sym_spread_expression,
  [sym_multiplicative_expression] = sym_multiplicative_expression,
  [sym_additive_expression] = sym_additive_expression,
  [sym_range_expression] = sym_range_expression,
  [sym_infix_expression] = sym_infix_expression,
  [sym_elvis_expression] = sym_elvis_expression,
  [sym_check_expression] = sym_check_expression,
  [sym_comparison_expression] = sym_comparison_expression,
  [sym_equality_expression] = sym_equality_expression,
  [sym_conjunction_expression] = sym_conjunction_expression,
  [sym_disjunction_expression] = sym_disjunction_expression,
  [sym_indexing_suffix] = sym_indexing_suffix,
  [sym_navigation_suffix] = sym_navigation_suffix,
  [sym_call_suffix] = sym_call_suffix,
  [sym__generic_call_suffix] = sym_call_suffix,
  [sym_annotated_lambda] = sym_annotated_lambda,
  [sym_type_arguments] = sym_type_arguments,
  [sym_value_arguments] = sym_value_arguments,
  [sym_value_argument] = sym_value_argument,
  [sym__primary_expression] = sym__primary_expression,
  [sym_parenthesized_expression] = sym_parenthesized_expression,
  [sym_collection_literal] = sym_collection_literal,
  [sym_string_literal] = sym_string_literal,
  [sym_lambda_literal] = sym_lambda_literal,
  [sym__multi_variable_declaration_expr] = sym_multi_variable_declaration,
  [sym_multi_variable_declaration] = sym_multi_variable_declaration,
  [sym_lambda_parameters] = sym_lambda_parameters,
  [sym_anonymous_function] = sym_anonymous_function,
  [sym__optionally_typed_parameter] = sym_parameter,
  [sym_object_literal] = sym_object_literal,
  [sym_this_expression] = sym_this_expression,
  [sym_super_expression] = sym_super_expression,
  [sym_if_expression] = sym_if_expression,
  [sym_when_subject] = sym_when_subject,
  [sym__when_subject_variable] = sym__when_subject_variable,
  [sym_when_expression] = sym_when_expression,
  [sym_when_entry] = sym_when_entry,
  [sym_guard_condition] = sym_guard_condition,
  [sym_when_condition] = sym_when_condition,
  [sym_range_test] = sym_range_test,
  [sym_type_test] = sym_type_test,
  [sym_try_expression] = sym_try_expression,
  [sym_catch_block] = sym_catch_block,
  [sym_finally_block] = sym_finally_block,
  [sym_jump_expression] = sym_jump_expression,
  [sym__callable_reference_name] = sym__callable_reference_name,
  [sym_callable_reference] = sym_callable_reference,
  [sym__comparison_operator] = sym__comparison_operator,
  [sym__postfix_unary_expression] = sym__postfix_unary_expression,
  [sym_directly_assignable_expression] = sym_directly_assignable_expression,
  [sym_modifiers] = sym_modifiers,
  [sym_parameter_modifiers] = sym_parameter_modifiers,
  [sym_type_modifiers] = sym_type_modifiers,
  [sym__type_modifier] = sym__type_modifier,
  [sym_class_modifier] = sym_class_modifier,
  [sym_member_modifier] = sym_member_modifier,
  [sym_visibility_modifier] = sym_visibility_modifier,
  [sym_variance_modifier] = sym_variance_modifier,
  [sym_type_parameter_modifiers] = sym_type_parameter_modifiers,
  [sym_function_modifier] = sym_function_modifier,
  [sym_property_modifier] = sym_property_modifier,
  [sym_inheritance_modifier] = sym_inheritance_modifier,
  [sym_parameter_modifier] = sym_parameter_modifier,
  [sym_reification_modifier] = sym_reification_modifier,
  [sym_platform_modifier] = sym_platform_modifier,
  [sym_annotation] = sym_annotation,
  [sym_use_site_target] = sym_use_site_target,
  [sym__use_site_target_name] = sym__use_site_target_name,
  [sym_non_file_annotation_target] = sym_use_site_target,
  [sym__unescaped_annotation] = sym__unescaped_annotation,
  [sym_simple_identifier] = sym_simple_identifier,
  [sym_identifier] = sym_identifier,
  [sym__import_identifier] = sym__import_identifier,
  [sym__return_at] = sym__return_at,
  [sym_unsigned_literal] = sym_unsigned_literal,
  [sym_long_literal] = sym_long_literal,
  [sym_boolean_literal] = sym_boolean_literal,
  [sym_character_literal] = sym_character_literal,
  [sym_character_escape_seq] = sym_character_escape_seq,
  [sym__lexical_identifier] = sym__lexical_identifier,
  [sym__backtick_identifier] = sym__backtick_identifier,
  [aux_sym_source_file_repeat1] = aux_sym_source_file_repeat1,
  [aux_sym_source_file_repeat2] = aux_sym_source_file_repeat2,
  [aux_sym__file_annotation_body_repeat1] = aux_sym__file_annotation_body_repeat1,
  [aux_sym_package_modifiers_repeat1] = aux_sym_package_modifiers_repeat1,
  [aux_sym_import_list_repeat1] = aux_sym_import_list_repeat1,
  [aux_sym__class_parameters_repeat1] = aux_sym__class_parameters_repeat1,
  [aux_sym__delegation_specifiers_repeat1] = aux_sym__delegation_specifiers_repeat1,
  [aux_sym__annotated_delegation_specifier_repeat1] = aux_sym__annotated_delegation_specifier_repeat1,
  [aux_sym_type_parameters_repeat1] = aux_sym_type_parameters_repeat1,
  [aux_sym_type_constraints_repeat1] = aux_sym_type_constraints_repeat1,
  [aux_sym__class_member_declarations_repeat1] = aux_sym__class_member_declarations_repeat1,
  [aux_sym_function_value_parameters_repeat1] = aux_sym_function_value_parameters_repeat1,
  [aux_sym_context_receiver_repeat1] = aux_sym_context_receiver_repeat1,
  [aux_sym__enum_entries_repeat1] = aux_sym__enum_entries_repeat1,
  [aux_sym_nullable_type_repeat1] = aux_sym_nullable_type_repeat1,
  [aux_sym_user_type_repeat1] = aux_sym_user_type_repeat1,
  [aux_sym_type_projection_modifiers_repeat1] = aux_sym_type_projection_modifiers_repeat1,
  [aux_sym_function_type_parameters_repeat1] = aux_sym_function_type_parameters_repeat1,
  [aux_sym_statements_repeat1] = aux_sym_statements_repeat1,
  [aux_sym__statement_repeat1] = aux_sym__statement_repeat1,
  [aux_sym_indexing_suffix_repeat1] = aux_sym_indexing_suffix_repeat1,
  [aux_sym_type_arguments_repeat1] = aux_sym_type_arguments_repeat1,
  [aux_sym_value_arguments_repeat1] = aux_sym_value_arguments_repeat1,
  [aux_sym_string_literal_repeat1] = aux_sym_string_literal_repeat1,
  [aux_sym__multi_variable_declaration_expr_repeat1] = aux_sym__multi_variable_declaration_expr_repeat1,
  [aux_sym__multi_variable_declaration_expr_repeat2] = aux_sym__multi_variable_declaration_expr_repeat2,
  [aux_sym_multi_variable_declaration_repeat1] = aux_sym_multi_variable_declaration_repeat1,
  [aux_sym_lambda_parameters_repeat1] = aux_sym_lambda_parameters_repeat1,
  [aux_sym_when_expression_repeat1] = aux_sym_when_expression_repeat1,
  [aux_sym_when_entry_repeat1] = aux_sym_when_entry_repeat1,
  [aux_sym_try_expression_repeat1] = aux_sym_try_expression_repeat1,
  [aux_sym__callable_reference_nullable_repeat1] = aux_sym__callable_reference_nullable_repeat1,
  [aux_sym__postfix_unary_expression_repeat1] = aux_sym__postfix_unary_expression_repeat1,
  [aux_sym_modifiers_repeat1] = aux_sym_modifiers_repeat1,
  [aux_sym_parameter_modifiers_repeat1] = aux_sym_parameter_modifiers_repeat1,
  [aux_sym_type_modifiers_repeat1] = aux_sym_type_modifiers_repeat1,
  [aux_sym_type_parameter_modifiers_repeat1] = aux_sym_type_parameter_modifiers_repeat1,
  [aux_sym_identifier_repeat1] = aux_sym_identifier_repeat1,
  [alias_sym_interpolated_expression] = alias_sym_interpolated_expression,
  [alias_sym_interpolated_identifier] = alias_sym_interpolated_identifier,
  [alias_sym_interpolation_expression_end] = alias_sym_interpolation_expression_end,
  [alias_sym_type_identifier] = alias_sym_type_identifier,
};

static const TSSymbolMetadata ts_symbol_metadata[] = {
  [ts_builtin_sym_end] = {
    .visible = false,
    .named = true,
  },
  [sym__alpha_identifier] = {
    .visible = false,
    .named = true,
  },
  [anon_sym_POUND_BANG] = {
    .visible = true,
    .named = false,
  },
  [aux_sym_shebang_line_token1] = {
    .visible = false,
    .named = false,
  },
  [anon_sym_AT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_file] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COLON] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LBRACK] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RBRACK] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_package] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_import] = {
    .visible = true,
    .named = false,
  },
  [sym_wildcard_import] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_as] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_typealias] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_class] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_fun] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_interface] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_enum] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LBRACE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_SEMI] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RBRACE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LPAREN] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COMMA] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_RPAREN] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_val] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_var] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_suspend] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_by] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_QMARK_COLON] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_GT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_where] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_init] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_companion] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_object] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_context] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DOT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_field] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_get] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_set] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_constructor] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_this] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_super] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_dynamic] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_AMP] = {
    .visible = true,
    .named = false,
  },
  [sym_quest] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_STAR] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DASH_GT] = {
    .visible = true,
    .named = false,
  },
  [sym_label] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_for] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_in] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_while] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_do] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DOT_DOT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DOT_DOT_LT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_BANG] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_AMP_AMP] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PIPE_PIPE] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_data] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_if] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_else] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_when] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_try] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_catch] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_finally] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_throw] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_return] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_continue] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_break] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_COLON_COLON] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PLUS_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DASH_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_STAR_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_SLASH_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PERCENT_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_BANG_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_BANG_EQ_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_EQ_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_EQ_EQ_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_LT_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_GT_EQ] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_is] = {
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
  [anon_sym_SLASH] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PERCENT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_as_QMARK] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_PLUS_PLUS] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_DASH_DASH] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_BANG_BANG] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_QMARK_DOT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_sealed] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_annotation] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_inner] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_value] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_override] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_lateinit] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_public] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_private] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_internal] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_protected] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_out] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_tailrec] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_operator] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_infix] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_inline] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_external] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_const] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_abstract] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_final] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_open] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_vararg] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_noinline] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_crossinline] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_reified] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_expect] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_actual] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_all] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_property] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_receiver] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_param] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_setparam] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_delegate] = {
    .visible = true,
    .named = false,
  },
  [sym_line_comment] = {
    .visible = true,
    .named = true,
  },
  [sym_multiline_comment] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_return_AT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_continue_AT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_break_AT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_this_AT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_super_AT] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_AT2] = {
    .visible = true,
    .named = false,
  },
  [sym_real_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_integer_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_hex_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_bin_literal] = {
    .visible = true,
    .named = true,
  },
  [aux_sym_unsigned_literal_token1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_long_literal_token1] = {
    .visible = false,
    .named = false,
  },
  [anon_sym_true] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_false] = {
    .visible = true,
    .named = false,
  },
  [anon_sym_SQUOTE] = {
    .visible = true,
    .named = false,
  },
  [aux_sym_character_literal_token1] = {
    .visible = false,
    .named = false,
  },
  [sym_null_literal] = {
    .visible = true,
    .named = true,
  },
  [anon_sym_BSLASHu] = {
    .visible = true,
    .named = false,
  },
  [aux_sym__uni_character_literal_token1] = {
    .visible = false,
    .named = false,
  },
  [sym__escaped_identifier] = {
    .visible = false,
    .named = true,
  },
  [sym__automatic_semicolon] = {
    .visible = false,
    .named = true,
  },
  [sym__string_start] = {
    .visible = false,
    .named = true,
  },
  [sym__string_end] = {
    .visible = false,
    .named = true,
  },
  [sym_string_content] = {
    .visible = true,
    .named = true,
  },
  [sym__primary_constructor_keyword] = {
    .visible = false,
    .named = true,
  },
  [sym__import_dot] = {
    .visible = false,
    .named = true,
  },
  [sym__interpolation_expression_start] = {
    .visible = true,
    .named = true,
  },
  [sym__interpolation_identifier_start] = {
    .visible = true,
    .named = true,
  },
  [sym__by_delegation_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__primary_constructor_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__callable_reference_quest] = {
    .visible = true,
    .named = true,
  },
  [sym__comment_continuation_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__try_clause_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__backing_field_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__expression_end_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__delegate_start_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__delegate_end_hint] = {
    .visible = false,
    .named = true,
  },
  [sym__quoted_identifier] = {
    .visible = false,
    .named = true,
  },
  [sym__call_lambda_hint] = {
    .visible = false,
    .named = true,
  },
  [sym_source_file] = {
    .visible = true,
    .named = true,
  },
  [sym_shebang_line] = {
    .visible = true,
    .named = true,
  },
  [sym_file_annotation] = {
    .visible = true,
    .named = true,
  },
  [sym__file_annotation_body] = {
    .visible = false,
    .named = true,
  },
  [sym_package_header] = {
    .visible = true,
    .named = true,
  },
  [sym_package_modifiers] = {
    .visible = true,
    .named = true,
  },
  [sym_import_list] = {
    .visible = true,
    .named = true,
  },
  [sym_import_header] = {
    .visible = true,
    .named = true,
  },
  [sym_import_alias] = {
    .visible = true,
    .named = true,
  },
  [sym_type_alias] = {
    .visible = true,
    .named = true,
  },
  [sym_class_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym_primary_constructor] = {
    .visible = true,
    .named = true,
  },
  [sym_class_body] = {
    .visible = true,
    .named = true,
  },
  [sym__class_parameters] = {
    .visible = false,
    .named = true,
  },
  [sym_binding_pattern_kind] = {
    .visible = true,
    .named = true,
  },
  [sym_class_parameter] = {
    .visible = true,
    .named = true,
  },
  [sym__delegation_specifiers] = {
    .visible = false,
    .named = true,
  },
  [sym_delegation_specifier] = {
    .visible = true,
    .named = true,
  },
  [sym_constructor_invocation] = {
    .visible = true,
    .named = true,
  },
  [sym__annotation_constructor_invocation] = {
    .visible = true,
    .named = true,
  },
  [sym__annotated_delegation_specifier] = {
    .visible = false,
    .named = true,
  },
  [sym_explicit_delegation] = {
    .visible = true,
    .named = true,
  },
  [sym__expression_no_trailing_lambda] = {
    .visible = false,
    .named = true,
  },
  [sym__elvis_expression_no_trailing_lambda] = {
    .visible = true,
    .named = true,
  },
  [sym__primary_expression_no_trailing_lambda] = {
    .visible = false,
    .named = true,
  },
  [sym_call_expression_no_trailing_lambda] = {
    .visible = true,
    .named = true,
  },
  [sym__call_suffix_no_trailing_lambda] = {
    .visible = true,
    .named = true,
  },
  [sym__generic_call_suffix_no_trailing_lambda] = {
    .visible = true,
    .named = true,
  },
  [sym_type_parameters] = {
    .visible = true,
    .named = true,
  },
  [sym_type_parameter] = {
    .visible = true,
    .named = true,
  },
  [sym_type_constraints] = {
    .visible = true,
    .named = true,
  },
  [sym_type_constraint] = {
    .visible = true,
    .named = true,
  },
  [sym__class_member_declarations] = {
    .visible = false,
    .named = true,
  },
  [sym_anonymous_initializer] = {
    .visible = true,
    .named = true,
  },
  [sym_companion_object] = {
    .visible = true,
    .named = true,
  },
  [sym_function_value_parameters] = {
    .visible = true,
    .named = true,
  },
  [sym__function_value_parameter] = {
    .visible = false,
    .named = true,
  },
  [sym_receiver_type] = {
    .visible = true,
    .named = true,
  },
  [sym_annotated_function_type_receiver] = {
    .visible = true,
    .named = true,
  },
  [sym_context_receiver] = {
    .visible = true,
    .named = true,
  },
  [sym_function_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym_function_body] = {
    .visible = true,
    .named = true,
  },
  [sym_variable_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym__name_based_destructuring_entry_expr] = {
    .visible = true,
    .named = true,
  },
  [sym__name_based_destructuring_entry] = {
    .visible = true,
    .named = true,
  },
  [sym__positional_destructuring_entry] = {
    .visible = true,
    .named = true,
  },
  [sym_property_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym__property_accessors] = {
    .visible = false,
    .named = true,
  },
  [sym_backing_field] = {
    .visible = true,
    .named = true,
  },
  [sym_property_delegate] = {
    .visible = true,
    .named = true,
  },
  [sym_destructuring_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym_getter] = {
    .visible = true,
    .named = true,
  },
  [sym_setter] = {
    .visible = true,
    .named = true,
  },
  [sym_parameter_with_optional_type] = {
    .visible = true,
    .named = true,
  },
  [sym_parameter] = {
    .visible = true,
    .named = true,
  },
  [sym_object_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym_secondary_constructor] = {
    .visible = true,
    .named = true,
  },
  [sym_constructor_delegation_call] = {
    .visible = true,
    .named = true,
  },
  [sym_enum_class_body] = {
    .visible = true,
    .named = true,
  },
  [sym__enum_entries] = {
    .visible = false,
    .named = true,
  },
  [sym_enum_entry] = {
    .visible = true,
    .named = true,
  },
  [sym__type] = {
    .visible = false,
    .named = true,
  },
  [sym__type_reference] = {
    .visible = false,
    .named = true,
  },
  [sym__dynamic_type] = {
    .visible = false,
    .named = true,
  },
  [sym_not_nullable_type] = {
    .visible = true,
    .named = true,
  },
  [sym_nullable_type] = {
    .visible = true,
    .named = true,
  },
  [sym_user_type] = {
    .visible = true,
    .named = true,
  },
  [sym__simple_user_type] = {
    .visible = false,
    .named = true,
  },
  [sym_type_projection] = {
    .visible = true,
    .named = true,
  },
  [sym_type_projection_modifiers] = {
    .visible = true,
    .named = true,
  },
  [sym_function_type] = {
    .visible = true,
    .named = true,
  },
  [sym_function_type_parameters] = {
    .visible = true,
    .named = true,
  },
  [sym_parenthesized_type] = {
    .visible = true,
    .named = true,
  },
  [sym_parenthesized_user_type] = {
    .visible = true,
    .named = true,
  },
  [sym_statements] = {
    .visible = true,
    .named = true,
  },
  [sym__statement] = {
    .visible = false,
    .named = true,
  },
  [sym__annotated_statement] = {
    .visible = true,
    .named = true,
  },
  [aux_sym__statement_annotations] = {
    .visible = false,
    .named = false,
  },
  [sym__statement_annotation] = {
    .visible = true,
    .named = true,
  },
  [sym_control_structure_body] = {
    .visible = true,
    .named = true,
  },
  [sym__block] = {
    .visible = false,
    .named = true,
  },
  [sym_for_statement] = {
    .visible = true,
    .named = true,
  },
  [sym_while_statement] = {
    .visible = true,
    .named = true,
  },
  [sym_do_while_statement] = {
    .visible = true,
    .named = true,
  },
  [sym_assignment] = {
    .visible = true,
    .named = true,
  },
  [sym__expression] = {
    .visible = false,
    .named = true,
  },
  [sym_postfix_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_call_expression] = {
    .visible = true,
    .named = true,
  },
  [sym__generic_call_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_indexing_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_navigation_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_prefix_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_as_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_spread_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_multiplicative_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_additive_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_range_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_infix_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_elvis_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_check_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_comparison_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_equality_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_conjunction_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_disjunction_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_indexing_suffix] = {
    .visible = true,
    .named = true,
  },
  [sym_navigation_suffix] = {
    .visible = true,
    .named = true,
  },
  [sym_call_suffix] = {
    .visible = true,
    .named = true,
  },
  [sym__generic_call_suffix] = {
    .visible = true,
    .named = true,
  },
  [sym_annotated_lambda] = {
    .visible = true,
    .named = true,
  },
  [sym_type_arguments] = {
    .visible = true,
    .named = true,
  },
  [sym_value_arguments] = {
    .visible = true,
    .named = true,
  },
  [sym_value_argument] = {
    .visible = true,
    .named = true,
  },
  [sym__primary_expression] = {
    .visible = false,
    .named = true,
  },
  [sym_parenthesized_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_collection_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_string_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_lambda_literal] = {
    .visible = true,
    .named = true,
  },
  [sym__multi_variable_declaration_expr] = {
    .visible = true,
    .named = true,
  },
  [sym_multi_variable_declaration] = {
    .visible = true,
    .named = true,
  },
  [sym_lambda_parameters] = {
    .visible = true,
    .named = true,
  },
  [sym_anonymous_function] = {
    .visible = true,
    .named = true,
  },
  [sym__optionally_typed_parameter] = {
    .visible = true,
    .named = true,
  },
  [sym_object_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_this_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_super_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_if_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_when_subject] = {
    .visible = true,
    .named = true,
  },
  [sym__when_subject_variable] = {
    .visible = false,
    .named = true,
  },
  [sym_when_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_when_entry] = {
    .visible = true,
    .named = true,
  },
  [sym_guard_condition] = {
    .visible = true,
    .named = true,
  },
  [sym_when_condition] = {
    .visible = true,
    .named = true,
  },
  [sym_range_test] = {
    .visible = true,
    .named = true,
  },
  [sym_type_test] = {
    .visible = true,
    .named = true,
  },
  [sym_try_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_catch_block] = {
    .visible = true,
    .named = true,
  },
  [sym_finally_block] = {
    .visible = true,
    .named = true,
  },
  [sym_jump_expression] = {
    .visible = true,
    .named = true,
  },
  [sym__callable_reference_name] = {
    .visible = false,
    .named = true,
  },
  [sym_callable_reference] = {
    .visible = true,
    .named = true,
  },
  [sym__comparison_operator] = {
    .visible = false,
    .named = true,
  },
  [sym__postfix_unary_expression] = {
    .visible = false,
    .named = true,
  },
  [sym_directly_assignable_expression] = {
    .visible = true,
    .named = true,
  },
  [sym_modifiers] = {
    .visible = true,
    .named = true,
  },
  [sym_parameter_modifiers] = {
    .visible = true,
    .named = true,
  },
  [sym_type_modifiers] = {
    .visible = true,
    .named = true,
  },
  [sym__type_modifier] = {
    .visible = false,
    .named = true,
  },
  [sym_class_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_member_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_visibility_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_variance_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_type_parameter_modifiers] = {
    .visible = true,
    .named = true,
  },
  [sym_function_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_property_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_inheritance_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_parameter_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_reification_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_platform_modifier] = {
    .visible = true,
    .named = true,
  },
  [sym_annotation] = {
    .visible = true,
    .named = true,
  },
  [sym_use_site_target] = {
    .visible = true,
    .named = true,
  },
  [sym__use_site_target_name] = {
    .visible = false,
    .named = true,
  },
  [sym_non_file_annotation_target] = {
    .visible = true,
    .named = true,
  },
  [sym__unescaped_annotation] = {
    .visible = false,
    .named = true,
  },
  [sym_simple_identifier] = {
    .visible = true,
    .named = true,
  },
  [sym_identifier] = {
    .visible = true,
    .named = true,
  },
  [sym__import_identifier] = {
    .visible = false,
    .named = true,
  },
  [sym__return_at] = {
    .visible = false,
    .named = true,
  },
  [sym_unsigned_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_long_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_boolean_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_character_literal] = {
    .visible = true,
    .named = true,
  },
  [sym_character_escape_seq] = {
    .visible = true,
    .named = true,
  },
  [sym__lexical_identifier] = {
    .visible = false,
    .named = true,
  },
  [sym__backtick_identifier] = {
    .visible = false,
    .named = true,
  },
  [aux_sym_source_file_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_source_file_repeat2] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__file_annotation_body_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_package_modifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_import_list_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__class_parameters_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__delegation_specifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__annotated_delegation_specifier_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_type_parameters_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_type_constraints_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__class_member_declarations_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_function_value_parameters_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_context_receiver_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__enum_entries_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_nullable_type_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_user_type_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_type_projection_modifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_function_type_parameters_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_statements_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__statement_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_indexing_suffix_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_type_arguments_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_value_arguments_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_string_literal_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__multi_variable_declaration_expr_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__multi_variable_declaration_expr_repeat2] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_multi_variable_declaration_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_lambda_parameters_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_when_expression_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_when_entry_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_try_expression_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__callable_reference_nullable_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym__postfix_unary_expression_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_modifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_parameter_modifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_type_modifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_type_parameter_modifiers_repeat1] = {
    .visible = false,
    .named = false,
  },
  [aux_sym_identifier_repeat1] = {
    .visible = false,
    .named = false,
  },
  [alias_sym_interpolated_expression] = {
    .visible = true,
    .named = true,
  },
  [alias_sym_interpolated_identifier] = {
    .visible = true,
    .named = true,
  },
  [alias_sym_interpolation_expression_end] = {
    .visible = true,
    .named = true,
  },
  [alias_sym_type_identifier] = {
    .visible = true,
    .named = true,
  },
};

enum ts_field_identifiers {
  field_alternative = 1,
  field_condition = 2,
  field_consequence = 3,
  field_receiver = 4,
};

static const char * const ts_field_names[] = {
  [0] = NULL,
  [field_alternative] = "alternative",
  [field_condition] = "condition",
  [field_consequence] = "consequence",
  [field_receiver] = "receiver",
};

static const TSFieldMapSlice ts_field_map_slices[PRODUCTION_ID_COUNT] = {
  [7] = {.index = 0, .length = 1},
  [9] = {.index = 1, .length = 1},
  [10] = {.index = 2, .length = 1},
  [12] = {.index = 3, .length = 1},
  [13] = {.index = 4, .length = 2},
  [14] = {.index = 6, .length = 1},
  [17] = {.index = 7, .length = 2},
  [18] = {.index = 9, .length = 1},
  [20] = {.index = 10, .length = 2},
  [21] = {.index = 12, .length = 3},
  [22] = {.index = 15, .length = 3},
};

static const TSFieldMapEntry ts_field_map_entries[] = {
  [0] =
    {field_receiver, 1},
  [1] =
    {field_receiver, 1, .inherited = true},
  [2] =
    {field_receiver, 2},
  [3] =
    {field_condition, 2},
  [4] =
    {field_condition, 2},
    {field_consequence, 4},
  [6] =
    {field_receiver, 3},
  [7] =
    {field_alternative, 5},
    {field_condition, 2},
  [9] =
    {field_receiver, 0},
  [10] =
    {field_alternative, 6},
    {field_condition, 2},
  [12] =
    {field_alternative, 6},
    {field_condition, 2},
    {field_consequence, 4},
  [15] =
    {field_alternative, 7},
    {field_condition, 2},
    {field_consequence, 4},
};

static const TSSymbol ts_alias_sequences[PRODUCTION_ID_COUNT][MAX_ALIAS_SEQUENCE_LENGTH] = {
  [0] = {0},
  [1] = {
    [0] = alias_sym_type_identifier,
  },
  [2] = {
    [1] = alias_sym_type_identifier,
  },
  [3] = {
    [1] = sym_label,
  },
  [4] = {
    [1] = alias_sym_interpolated_identifier,
  },
  [5] = {
    [1] = sym_identifier,
  },
  [6] = {
    [2] = alias_sym_type_identifier,
  },
  [8] = {
    [1] = alias_sym_interpolated_expression,
    [2] = alias_sym_interpolation_expression_end,
  },
  [11] = {
    [3] = alias_sym_type_identifier,
  },
  [15] = {
    [0] = sym_call_expression,
  },
  [16] = {
    [5] = alias_sym_type_identifier,
  },
  [19] = {
    [0] = sym_call_expression,
    [1] = sym_call_expression,
  },
};

static const uint16_t ts_non_terminal_alias_map[] = {
  sym__expression, 2,
    sym__expression,
    alias_sym_interpolated_expression,
  sym_simple_identifier, 3,
    sym_simple_identifier,
    alias_sym_interpolated_identifier,
    alias_sym_type_identifier,
  sym__import_identifier, 2,
    sym__import_identifier,
    sym_identifier,
  sym__lexical_identifier, 3,
    sym__lexical_identifier,
    alias_sym_type_identifier,
    sym_label,
  0,
};

static TSStateId ts_primary_state_ids[STATE_COUNT];
_Static_assert(sizeof(ts_primary_state_ids) == 22894, "ts_primary_state_ids");

static TSCharacterRange sym__alpha_identifier_character_set_1[] = {
  {'A', 'Z'}, {'_', '_'}, {'a', 'z'}, {0xaa, 0xaa}, {0xb5, 0xb5}, {0xba, 0xba}, {0xc0, 0xd6}, {0xd8, 0xf6},
  {0xf8, 0x2c1}, {0x2c6, 0x2d1}, {0x2e0, 0x2e4}, {0x2ec, 0x2ec}, {0x2ee, 0x2ee}, {0x370, 0x374}, {0x376, 0x377}, {0x37a, 0x37d},
  {0x37f, 0x37f}, {0x386, 0x386}, {0x388, 0x38a}, {0x38c, 0x38c}, {0x38e, 0x3a1}, {0x3a3, 0x3f5}, {0x3f7, 0x481}, {0x48a, 0x52f},
  {0x531, 0x556}, {0x559, 0x559}, {0x560, 0x588}, {0x5d0, 0x5ea}, {0x5ef, 0x5f2}, {0x620, 0x64a}, {0x66e, 0x66f}, {0x671, 0x6d3},
  {0x6d5, 0x6d5}, {0x6e5, 0x6e6}, {0x6ee, 0x6ef}, {0x6fa, 0x6fc}, {0x6ff, 0x6ff}, {0x710, 0x710}, {0x712, 0x72f}, {0x74d, 0x7a5},
  {0x7b1, 0x7b1}, {0x7ca, 0x7ea}, {0x7f4, 0x7f5}, {0x7fa, 0x7fa}, {0x800, 0x815}, {0x81a, 0x81a}, {0x824, 0x824}, {0x828, 0x828},
  {0x840, 0x858}, {0x860, 0x86a}, {0x870, 0x887}, {0x889, 0x88e}, {0x8a0, 0x8c9}, {0x904, 0x939}, {0x93d, 0x93d}, {0x950, 0x950},
  {0x958, 0x961}, {0x971, 0x980}, {0x985, 0x98c}, {0x98f, 0x990}, {0x993, 0x9a8}, {0x9aa, 0x9b0}, {0x9b2, 0x9b2}, {0x9b6, 0x9b9},
  {0x9bd, 0x9bd}, {0x9ce, 0x9ce}, {0x9dc, 0x9dd}, {0x9df, 0x9e1}, {0x9f0, 0x9f1}, {0x9fc, 0x9fc}, {0xa05, 0xa0a}, {0xa0f, 0xa10},
  {0xa13, 0xa28}, {0xa2a, 0xa30}, {0xa32, 0xa33}, {0xa35, 0xa36}, {0xa38, 0xa39}, {0xa59, 0xa5c}, {0xa5e, 0xa5e}, {0xa72, 0xa74},
  {0xa85, 0xa8d}, {0xa8f, 0xa91}, {0xa93, 0xaa8}, {0xaaa, 0xab0}, {0xab2, 0xab3}, {0xab5, 0xab9}, {0xabd, 0xabd}, {0xad0, 0xad0},
  {0xae0, 0xae1}, {0xaf9, 0xaf9}, {0xb05, 0xb0c}, {0xb0f, 0xb10}, {0xb13, 0xb28}, {0xb2a, 0xb30}, {0xb32, 0xb33}, {0xb35, 0xb39},
  {0xb3d, 0xb3d}, {0xb5c, 0xb5d}, {0xb5f, 0xb61}, {0xb71, 0xb71}, {0xb83, 0xb83}, {0xb85, 0xb8a}, {0xb8e, 0xb90}, {0xb92, 0xb95},
  {0xb99, 0xb9a}, {0xb9c, 0xb9c}, {0xb9e, 0xb9f}, {0xba3, 0xba4}, {0xba8, 0xbaa}, {0xbae, 0xbb9}, {0xbd0, 0xbd0}, {0xc05, 0xc0c},
  {0xc0e, 0xc10}, {0xc12, 0xc28}, {0xc2a, 0xc39}, {0xc3d, 0xc3d}, {0xc58, 0xc5a}, {0xc5d, 0xc5d}, {0xc60, 0xc61}, {0xc80, 0xc80},
  {0xc85, 0xc8c}, {0xc8e, 0xc90}, {0xc92, 0xca8}, {0xcaa, 0xcb3}, {0xcb5, 0xcb9}, {0xcbd, 0xcbd}, {0xcdd, 0xcde}, {0xce0, 0xce1},
  {0xcf1, 0xcf2}, {0xd04, 0xd0c}, {0xd0e, 0xd10}, {0xd12, 0xd3a}, {0xd3d, 0xd3d}, {0xd4e, 0xd4e}, {0xd54, 0xd56}, {0xd5f, 0xd61},
  {0xd7a, 0xd7f}, {0xd85, 0xd96}, {0xd9a, 0xdb1}, {0xdb3, 0xdbb}, {0xdbd, 0xdbd}, {0xdc0, 0xdc6}, {0xe01, 0xe30}, {0xe32, 0xe33},
  {0xe40, 0xe46}, {0xe81, 0xe82}, {0xe84, 0xe84}, {0xe86, 0xe8a}, {0xe8c, 0xea3}, {0xea5, 0xea5}, {0xea7, 0xeb0}, {0xeb2, 0xeb3},
  {0xebd, 0xebd}, {0xec0, 0xec4}, {0xec6, 0xec6}, {0xedc, 0xedf}, {0xf00, 0xf00}, {0xf40, 0xf47}, {0xf49, 0xf6c}, {0xf88, 0xf8c},
  {0x1000, 0x102a}, {0x103f, 0x103f}, {0x1050, 0x1055}, {0x105a, 0x105d}, {0x1061, 0x1061}, {0x1065, 0x1066}, {0x106e, 0x1070}, {0x1075, 0x1081},
  {0x108e, 0x108e}, {0x10a0, 0x10c5}, {0x10c7, 0x10c7}, {0x10cd, 0x10cd}, {0x10d0, 0x10fa}, {0x10fc, 0x1248}, {0x124a, 0x124d}, {0x1250, 0x1256},
  {0x1258, 0x1258}, {0x125a, 0x125d}, {0x1260, 0x1288}, {0x128a, 0x128d}, {0x1290, 0x12b0}, {0x12b2, 0x12b5}, {0x12b8, 0x12be}, {0x12c0, 0x12c0},
  {0x12c2, 0x12c5}, {0x12c8, 0x12d6}, {0x12d8, 0x1310}, {0x1312, 0x1315}, {0x1318, 0x135a}, {0x1380, 0x138f}, {0x13a0, 0x13f5}, {0x13f8, 0x13fd},
  {0x1401, 0x166c}, {0x166f, 0x167f}, {0x1681, 0x169a}, {0x16a0, 0x16ea}, {0x16f1, 0x16f8}, {0x1700, 0x1711}, {0x171f, 0x1731}, {0x1740, 0x1751},
  {0x1760, 0x176c}, {0x176e, 0x1770}, {0x1780, 0x17b3}, {0x17d7, 0x17d7}, {0x17dc, 0x17dc}, {0x1820, 0x1878}, {0x1880, 0x1884}, {0x1887, 0x18a8},
  {0x18aa, 0x18aa}, {0x18b0, 0x18f5}, {0x1900, 0x191e}, {0x1950, 0x196d}, {0x1970, 0x1974}, {0x1980, 0x19ab}, {0x19b0, 0x19c9}, {0x1a00, 0x1a16},
  {0x1a20, 0x1a54}, {0x1aa7, 0x1aa7}, {0x1b05, 0x1b33}, {0x1b45, 0x1b4c}, {0x1b83, 0x1ba0}, {0x1bae, 0x1baf}, {0x1bba, 0x1be5}, {0x1c00, 0x1c23},
  {0x1c4d, 0x1c4f}, {0x1c5a, 0x1c7d}, {0x1c80, 0x1c88}, {0x1c90, 0x1cba}, {0x1cbd, 0x1cbf}, {0x1ce9, 0x1cec}, {0x1cee, 0x1cf3}, {0x1cf5, 0x1cf6},
  {0x1cfa, 0x1cfa}, {0x1d00, 0x1dbf}, {0x1e00, 0x1f15}, {0x1f18, 0x1f1d}, {0x1f20, 0x1f45}, {0x1f48, 0x1f4d}, {0x1f50, 0x1f57}, {0x1f59, 0x1f59},
  {0x1f5b, 0x1f5b}, {0x1f5d, 0x1f5d}, {0x1f5f, 0x1f7d}, {0x1f80, 0x1fb4}, {0x1fb6, 0x1fbc}, {0x1fbe, 0x1fbe}, {0x1fc2, 0x1fc4}, {0x1fc6, 0x1fcc},
  {0x1fd0, 0x1fd3}, {0x1fd6, 0x1fdb}, {0x1fe0, 0x1fec}, {0x1ff2, 0x1ff4}, {0x1ff6, 0x1ffc}, {0x2071, 0x2071}, {0x207f, 0x207f}, {0x2090, 0x209c},
  {0x2102, 0x2102}, {0x2107, 0x2107}, {0x210a, 0x2113}, {0x2115, 0x2115}, {0x2119, 0x211d}, {0x2124, 0x2124}, {0x2126, 0x2126}, {0x2128, 0x2128},
  {0x212a, 0x212d}, {0x212f, 0x2139}, {0x213c, 0x213f}, {0x2145, 0x2149}, {0x214e, 0x214e}, {0x2183, 0x2184}, {0x2c00, 0x2ce4}, {0x2ceb, 0x2cee},
  {0x2cf2, 0x2cf3}, {0x2d00, 0x2d25}, {0x2d27, 0x2d27}, {0x2d2d, 0x2d2d}, {0x2d30, 0x2d67}, {0x2d6f, 0x2d6f}, {0x2d80, 0x2d96}, {0x2da0, 0x2da6},
  {0x2da8, 0x2dae}, {0x2db0, 0x2db6}, {0x2db8, 0x2dbe}, {0x2dc0, 0x2dc6}, {0x2dc8, 0x2dce}, {0x2dd0, 0x2dd6}, {0x2dd8, 0x2dde}, {0x2e2f, 0x2e2f},
  {0x3005, 0x3006}, {0x3031, 0x3035}, {0x303b, 0x303c}, {0x3041, 0x3096}, {0x309d, 0x309f}, {0x30a1, 0x30fa}, {0x30fc, 0x30ff}, {0x3105, 0x312f},
  {0x3131, 0x318e}, {0x31a0, 0x31bf}, {0x31f0, 0x31ff}, {0x3400, 0x4dbf}, {0x4e00, 0x9ffc}, {0x9fff, 0xa48c}, {0xa4d0, 0xa4fd}, {0xa500, 0xa60c},
  {0xa610, 0xa61f}, {0xa62a, 0xa62b}, {0xa640, 0xa66e}, {0xa67f, 0xa69d}, {0xa6a0, 0xa6e5}, {0xa717, 0xa71f}, {0xa722, 0xa788}, {0xa78b, 0xa7ca},
  {0xa7d0, 0xa7d1}, {0xa7d3, 0xa7d3}, {0xa7d5, 0xa7d9}, {0xa7f2, 0xa801}, {0xa803, 0xa805}, {0xa807, 0xa80a}, {0xa80c, 0xa822}, {0xa840, 0xa873},
  {0xa882, 0xa8b3}, {0xa8f2, 0xa8f7}, {0xa8fb, 0xa8fb}, {0xa8fd, 0xa8fe}, {0xa90a, 0xa925}, {0xa930, 0xa946}, {0xa960, 0xa97c}, {0xa984, 0xa9b2},
  {0xa9cf, 0xa9cf}, {0xa9e0, 0xa9e4}, {0xa9e6, 0xa9ef}, {0xa9fa, 0xa9fe}, {0xaa00, 0xaa28}, {0xaa40, 0xaa42}, {0xaa44, 0xaa4b}, {0xaa60, 0xaa76},
  {0xaa7a, 0xaa7a}, {0xaa7e, 0xaaaf}, {0xaab1, 0xaab1}, {0xaab5, 0xaab6}, {0xaab9, 0xaabd}, {0xaac0, 0xaac0}, {0xaac2, 0xaac2}, {0xaadb, 0xaadd},
  {0xaae0, 0xaaea}, {0xaaf2, 0xaaf4}, {0xab01, 0xab06}, {0xab09, 0xab0e}, {0xab11, 0xab16}, {0xab20, 0xab26}, {0xab28, 0xab2e}, {0xab30, 0xab5a},
  {0xab5c, 0xab69}, {0xab70, 0xabe2}, {0xac00, 0xd7a3}, {0xd7b0, 0xd7c6}, {0xd7cb, 0xd7fb}, {0xf900, 0xfa6d}, {0xfa70, 0xfad9}, {0xfb00, 0xfb06},
  {0xfb13, 0xfb17}, {0xfb1d, 0xfb1d}, {0xfb1f, 0xfb28}, {0xfb2a, 0xfb36}, {0xfb38, 0xfb3c}, {0xfb3e, 0xfb3e}, {0xfb40, 0xfb41}, {0xfb43, 0xfb44},
  {0xfb46, 0xfbb1}, {0xfbd3, 0xfd3d}, {0xfd50, 0xfd8f}, {0xfd92, 0xfdc7}, {0xfdf0, 0xfdfb}, {0xfe70, 0xfe74}, {0xfe76, 0xfefc}, {0xff21, 0xff3a},
  {0xff41, 0xff5a}, {0xff66, 0xffbe}, {0xffc2, 0xffc7}, {0xffca, 0xffcf}, {0xffd2, 0xffd7}, {0xffda, 0xffdc}, {0x10000, 0x1000b}, {0x1000d, 0x10026},
  {0x10028, 0x1003a}, {0x1003c, 0x1003d}, {0x1003f, 0x1004d}, {0x10050, 0x1005d}, {0x10080, 0x100fa}, {0x10280, 0x1029c}, {0x102a0, 0x102d0}, {0x10300, 0x1031f},
  {0x1032d, 0x10340}, {0x10342, 0x10349}, {0x10350, 0x10375}, {0x10380, 0x1039d}, {0x103a0, 0x103c3}, {0x103c8, 0x103cf}, {0x10400, 0x1049d}, {0x104b0, 0x104d3},
  {0x104d8, 0x104fb}, {0x10500, 0x10527}, {0x10530, 0x10563}, {0x10570, 0x1057a}, {0x1057c, 0x1058a}, {0x1058c, 0x10592}, {0x10594, 0x10595}, {0x10597, 0x105a1},
  {0x105a3, 0x105b1}, {0x105b3, 0x105b9}, {0x105bb, 0x105bc}, {0x10600, 0x10736}, {0x10740, 0x10755}, {0x10760, 0x10767}, {0x10780, 0x10785}, {0x10787, 0x107b0},
  {0x107b2, 0x107ba}, {0x10800, 0x10805}, {0x10808, 0x10808}, {0x1080a, 0x10835}, {0x10837, 0x10838}, {0x1083c, 0x1083c}, {0x1083f, 0x10855}, {0x10860, 0x10876},
  {0x10880, 0x1089e}, {0x108e0, 0x108f2}, {0x108f4, 0x108f5}, {0x10900, 0x10915}, {0x10920, 0x10939}, {0x10980, 0x109b7}, {0x109be, 0x109bf}, {0x10a00, 0x10a00},
  {0x10a10, 0x10a13}, {0x10a15, 0x10a17}, {0x10a19, 0x10a35}, {0x10a60, 0x10a7c}, {0x10a80, 0x10a9c}, {0x10ac0, 0x10ac7}, {0x10ac9, 0x10ae4}, {0x10b00, 0x10b35},
  {0x10b40, 0x10b55}, {0x10b60, 0x10b72}, {0x10b80, 0x10b91}, {0x10c00, 0x10c48}, {0x10c80, 0x10cb2}, {0x10cc0, 0x10cf2}, {0x10d00, 0x10d23}, {0x10e80, 0x10ea9},
  {0x10eb0, 0x10eb1}, {0x10f00, 0x10f1c}, {0x10f27, 0x10f27}, {0x10f30, 0x10f45}, {0x10fb0, 0x10fc4}, {0x10fe0, 0x10ff6}, {0x11003, 0x11037}, {0x11083, 0x110af},
  {0x110d0, 0x110e8}, {0x11103, 0x11126}, {0x11144, 0x11144}, {0x11147, 0x11147}, {0x11150, 0x11172}, {0x11176, 0x11176}, {0x11183, 0x111b2}, {0x111c1, 0x111c4},
  {0x111da, 0x111da}, {0x111dc, 0x111dc}, {0x11200, 0x11211}, {0x11213, 0x1122b}, {0x11280, 0x11286}, {0x11288, 0x11288}, {0x1128a, 0x1128d}, {0x1128f, 0x1129d},
  {0x1129f, 0x112a8}, {0x112b0, 0x112de}, {0x11305, 0x1130c}, {0x1130f, 0x11310}, {0x11313, 0x11328}, {0x1132a, 0x11330}, {0x11332, 0x11333}, {0x11335, 0x11339},
  {0x1133d, 0x1133d}, {0x11350, 0x11350}, {0x1135d, 0x11361}, {0x11400, 0x11434}, {0x11447, 0x1144a}, {0x1145f, 0x11461}, {0x11480, 0x114af}, {0x114c4, 0x114c5},
  {0x114c7, 0x114c7}, {0x11580, 0x115ae}, {0x115d8, 0x115db}, {0x11600, 0x1162f}, {0x11644, 0x11644}, {0x11680, 0x116aa}, {0x116b8, 0x116b8}, {0x11700, 0x1171a},
  {0x11800, 0x1182b}, {0x118a0, 0x118df}, {0x118ff, 0x11906}, {0x11909, 0x11909}, {0x1190c, 0x11913}, {0x11915, 0x11916}, {0x11918, 0x1192f}, {0x1193f, 0x1193f},
  {0x11941, 0x11941}, {0x119a0, 0x119a7}, {0x119aa, 0x119d0}, {0x119e1, 0x119e1}, {0x119e3, 0x119e3}, {0x11a00, 0x11a00}, {0x11a0b, 0x11a32}, {0x11a3a, 0x11a3a},
  {0x11a50, 0x11a50}, {0x11a5c, 0x11a89}, {0x11a9d, 0x11a9d}, {0x11ac0, 0x11af8}, {0x11c00, 0x11c08}, {0x11c0a, 0x11c2e}, {0x11c40, 0x11c40}, {0x11c72, 0x11c8f},
  {0x11d00, 0x11d06}, {0x11d08, 0x11d09}, {0x11d0b, 0x11d30}, {0x11d46, 0x11d46}, {0x11d60, 0x11d65}, {0x11d67, 0x11d68}, {0x11d6a, 0x11d89}, {0x11d98, 0x11d98},
  {0x11ee0, 0x11ef2}, {0x11fb0, 0x11fb0}, {0x12000, 0x12399}, {0x12480, 0x12543}, {0x13000, 0x1342e}, {0x14400, 0x14646}, {0x16800, 0x16a38}, {0x16a40, 0x16a5e},
  {0x16ad0, 0x16aed}, {0x16b00, 0x16b2f}, {0x16b40, 0x16b43}, {0x16b63, 0x16b77}, {0x16b7d, 0x16b8f}, {0x16e40, 0x16e7f}, {0x16f00, 0x16f4a}, {0x16f50, 0x16f50},
  {0x16f93, 0x16f9f}, {0x16fe0, 0x16fe1}, {0x16fe3, 0x16fe3}, {0x17000, 0x187f7}, {0x18800, 0x18cd5}, {0x18d00, 0x18d08}, {0x1b000, 0x1b11e}, {0x1b150, 0x1b152},
  {0x1b164, 0x1b167}, {0x1b170, 0x1b2fb}, {0x1bc00, 0x1bc6a}, {0x1bc70, 0x1bc7c}, {0x1bc80, 0x1bc88}, {0x1bc90, 0x1bc99}, {0x1d400, 0x1d454}, {0x1d456, 0x1d49c},
  {0x1d49e, 0x1d49f}, {0x1d4a2, 0x1d4a2}, {0x1d4a5, 0x1d4a6}, {0x1d4a9, 0x1d4ac}, {0x1d4ae, 0x1d4b9}, {0x1d4bb, 0x1d4bb}, {0x1d4bd, 0x1d4c3}, {0x1d4c5, 0x1d505},
  {0x1d507, 0x1d50a}, {0x1d50d, 0x1d514}, {0x1d516, 0x1d51c}, {0x1d51e, 0x1d539}, {0x1d53b, 0x1d53e}, {0x1d540, 0x1d544}, {0x1d546, 0x1d546}, {0x1d54a, 0x1d550},
  {0x1d552, 0x1d6a5}, {0x1d6a8, 0x1d6c0}, {0x1d6c2, 0x1d6da}, {0x1d6dc, 0x1d6fa}, {0x1d6fc, 0x1d714}, {0x1d716, 0x1d734}, {0x1d736, 0x1d74e}, {0x1d750, 0x1d76e},
  {0x1d770, 0x1d788}, {0x1d78a, 0x1d7a8}, {0x1d7aa, 0x1d7c2}, {0x1d7c4, 0x1d7cb}, {0x1e100, 0x1e12c}, {0x1e137, 0x1e13d}, {0x1e14e, 0x1e14e}, {0x1e2c0, 0x1e2eb},
  {0x1e800, 0x1e8c4}, {0x1e900, 0x1e943}, {0x1e94b, 0x1e94b}, {0x1ee00, 0x1ee03}, {0x1ee05, 0x1ee1f}, {0x1ee21, 0x1ee22}, {0x1ee24, 0x1ee24}, {0x1ee27, 0x1ee27},
  {0x1ee29, 0x1ee32}, {0x1ee34, 0x1ee37}, {0x1ee39, 0x1ee39}, {0x1ee3b, 0x1ee3b}, {0x1ee42, 0x1ee42}, {0x1ee47, 0x1ee47}, {0x1ee49, 0x1ee49}, {0x1ee4b, 0x1ee4b},
  {0x1ee4d, 0x1ee4f}, {0x1ee51, 0x1ee52}, {0x1ee54, 0x1ee54}, {0x1ee57, 0x1ee57}, {0x1ee59, 0x1ee59}, {0x1ee5b, 0x1ee5b}, {0x1ee5d, 0x1ee5d}, {0x1ee5f, 0x1ee5f},
  {0x1ee61, 0x1ee62}, {0x1ee64, 0x1ee64}, {0x1ee67, 0x1ee6a}, {0x1ee6c, 0x1ee72}, {0x1ee74, 0x1ee77}, {0x1ee79, 0x1ee7c}, {0x1ee7e, 0x1ee7e}, {0x1ee80, 0x1ee89},
  {0x1ee8b, 0x1ee9b}, {0x1eea1, 0x1eea3}, {0x1eea5, 0x1eea9}, {0x1eeab, 0x1eebb}, {0x20000, 0x2a6dd}, {0x2a700, 0x2b734}, {0x2b740, 0x2b81d}, {0x2b820, 0x2cea1},
  {0x2ceb0, 0x2ebe0}, {0x2f800, 0x2fa1d}, {0x30000, 0x3134a},
};

static TSCharacterRange sym__alpha_identifier_character_set_2[] = {
  {'0', '9'}, {'A', 'Z'}, {'_', '_'}, {'a', 'z'}, {0xaa, 0xaa}, {0xb5, 0xb5}, {0xba, 0xba}, {0xc0, 0xd6},
  {0xd8, 0xf6}, {0xf8, 0x2c1}, {0x2c6, 0x2d1}, {0x2e0, 0x2e4}, {0x2ec, 0x2ec}, {0x2ee, 0x2ee}, {0x370, 0x374}, {0x376, 0x377},
  {0x37a, 0x37d}, {0x37f, 0x37f}, {0x386, 0x386}, {0x388, 0x38a}, {0x38c, 0x38c}, {0x38e, 0x3a1}, {0x3a3, 0x3f5}, {0x3f7, 0x481},
  {0x48a, 0x52f}, {0x531, 0x556}, {0x559, 0x559}, {0x560, 0x588}, {0x5d0, 0x5ea}, {0x5ef, 0x5f2}, {0x620, 0x64a}, {0x660, 0x669},
  {0x66e, 0x66f}, {0x671, 0x6d3}, {0x6d5, 0x6d5}, {0x6e5, 0x6e6}, {0x6ee, 0x6fc}, {0x6ff, 0x6ff}, {0x710, 0x710}, {0x712, 0x72f},
  {0x74d, 0x7a5}, {0x7b1, 0x7b1}, {0x7c0, 0x7ea}, {0x7f4, 0x7f5}, {0x7fa, 0x7fa}, {0x800, 0x815}, {0x81a, 0x81a}, {0x824, 0x824},
  {0x828, 0x828}, {0x840, 0x858}, {0x860, 0x86a}, {0x870, 0x887}, {0x889, 0x88e}, {0x8a0, 0x8c9}, {0x904, 0x939}, {0x93d, 0x93d},
  {0x950, 0x950}, {0x958, 0x961}, {0x966, 0x96f}, {0x971, 0x980}, {0x985, 0x98c}, {0x98f, 0x990}, {0x993, 0x9a8}, {0x9aa, 0x9b0},
  {0x9b2, 0x9b2}, {0x9b6, 0x9b9}, {0x9bd, 0x9bd}, {0x9ce, 0x9ce}, {0x9dc, 0x9dd}, {0x9df, 0x9e1}, {0x9e6, 0x9f1}, {0x9fc, 0x9fc},
  {0xa05, 0xa0a}, {0xa0f, 0xa10}, {0xa13, 0xa28}, {0xa2a, 0xa30}, {0xa32, 0xa33}, {0xa35, 0xa36}, {0xa38, 0xa39}, {0xa59, 0xa5c},
  {0xa5e, 0xa5e}, {0xa66, 0xa6f}, {0xa72, 0xa74}, {0xa85, 0xa8d}, {0xa8f, 0xa91}, {0xa93, 0xaa8}, {0xaaa, 0xab0}, {0xab2, 0xab3},
  {0xab5, 0xab9}, {0xabd, 0xabd}, {0xad0, 0xad0}, {0xae0, 0xae1}, {0xae6, 0xaef}, {0xaf9, 0xaf9}, {0xb05, 0xb0c}, {0xb0f, 0xb10},
  {0xb13, 0xb28}, {0xb2a, 0xb30}, {0xb32, 0xb33}, {0xb35, 0xb39}, {0xb3d, 0xb3d}, {0xb5c, 0xb5d}, {0xb5f, 0xb61}, {0xb66, 0xb6f},
  {0xb71, 0xb71}, {0xb83, 0xb83}, {0xb85, 0xb8a}, {0xb8e, 0xb90}, {0xb92, 0xb95}, {0xb99, 0xb9a}, {0xb9c, 0xb9c}, {0xb9e, 0xb9f},
  {0xba3, 0xba4}, {0xba8, 0xbaa}, {0xbae, 0xbb9}, {0xbd0, 0xbd0}, {0xbe6, 0xbef}, {0xc05, 0xc0c}, {0xc0e, 0xc10}, {0xc12, 0xc28},
  {0xc2a, 0xc39}, {0xc3d, 0xc3d}, {0xc58, 0xc5a}, {0xc5d, 0xc5d}, {0xc60, 0xc61}, {0xc66, 0xc6f}, {0xc80, 0xc80}, {0xc85, 0xc8c},
  {0xc8e, 0xc90}, {0xc92, 0xca8}, {0xcaa, 0xcb3}, {0xcb5, 0xcb9}, {0xcbd, 0xcbd}, {0xcdd, 0xcde}, {0xce0, 0xce1}, {0xce6, 0xcef},
  {0xcf1, 0xcf2}, {0xd04, 0xd0c}, {0xd0e, 0xd10}, {0xd12, 0xd3a}, {0xd3d, 0xd3d}, {0xd4e, 0xd4e}, {0xd54, 0xd56}, {0xd5f, 0xd61},
  {0xd66, 0xd6f}, {0xd7a, 0xd7f}, {0xd85, 0xd96}, {0xd9a, 0xdb1}, {0xdb3, 0xdbb}, {0xdbd, 0xdbd}, {0xdc0, 0xdc6}, {0xde6, 0xdef},
  {0xe01, 0xe30}, {0xe32, 0xe33}, {0xe40, 0xe46}, {0xe50, 0xe59}, {0xe81, 0xe82}, {0xe84, 0xe84}, {0xe86, 0xe8a}, {0xe8c, 0xea3},
  {0xea5, 0xea5}, {0xea7, 0xeb0}, {0xeb2, 0xeb3}, {0xebd, 0xebd}, {0xec0, 0xec4}, {0xec6, 0xec6}, {0xed0, 0xed9}, {0xedc, 0xedf},
  {0xf00, 0xf00}, {0xf20, 0xf29}, {0xf40, 0xf47}, {0xf49, 0xf6c}, {0xf88, 0xf8c}, {0x1000, 0x102a}, {0x103f, 0x1049}, {0x1050, 0x1055},
  {0x105a, 0x105d}, {0x1061, 0x1061}, {0x1065, 0x1066}, {0x106e, 0x1070}, {0x1075, 0x1081}, {0x108e, 0x108e}, {0x1090, 0x1099}, {0x10a0, 0x10c5},
  {0x10c7, 0x10c7}, {0x10cd, 0x10cd}, {0x10d0, 0x10fa}, {0x10fc, 0x1248}, {0x124a, 0x124d}, {0x1250, 0x1256}, {0x1258, 0x1258}, {0x125a, 0x125d},
  {0x1260, 0x1288}, {0x128a, 0x128d}, {0x1290, 0x12b0}, {0x12b2, 0x12b5}, {0x12b8, 0x12be}, {0x12c0, 0x12c0}, {0x12c2, 0x12c5}, {0x12c8, 0x12d6},
  {0x12d8, 0x1310}, {0x1312, 0x1315}, {0x1318, 0x135a}, {0x1380, 0x138f}, {0x13a0, 0x13f5}, {0x13f8, 0x13fd}, {0x1401, 0x166c}, {0x166f, 0x167f},
  {0x1681, 0x169a}, {0x16a0, 0x16ea}, {0x16f1, 0x16f8}, {0x1700, 0x1711}, {0x171f, 0x1731}, {0x1740, 0x1751}, {0x1760, 0x176c}, {0x176e, 0x1770},
  {0x1780, 0x17b3}, {0x17d7, 0x17d7}, {0x17dc, 0x17dc}, {0x17e0, 0x17e9}, {0x1810, 0x1819}, {0x1820, 0x1878}, {0x1880, 0x1884}, {0x1887, 0x18a8},
  {0x18aa, 0x18aa}, {0x18b0, 0x18f5}, {0x1900, 0x191e}, {0x1946, 0x196d}, {0x1970, 0x1974}, {0x1980, 0x19ab}, {0x19b0, 0x19c9}, {0x19d0, 0x19d9},
  {0x1a00, 0x1a16}, {0x1a20, 0x1a54}, {0x1a80, 0x1a89}, {0x1a90, 0x1a99}, {0x1aa7, 0x1aa7}, {0x1b05, 0x1b33}, {0x1b45, 0x1b4c}, {0x1b50, 0x1b59},
  {0x1b83, 0x1ba0}, {0x1bae, 0x1be5}, {0x1c00, 0x1c23}, {0x1c40, 0x1c49}, {0x1c4d, 0x1c7d}, {0x1c80, 0x1c88}, {0x1c90, 0x1cba}, {0x1cbd, 0x1cbf},
  {0x1ce9, 0x1cec}, {0x1cee, 0x1cf3}, {0x1cf5, 0x1cf6}, {0x1cfa, 0x1cfa}, {0x1d00, 0x1dbf}, {0x1e00, 0x1f15}, {0x1f18, 0x1f1d}, {0x1f20, 0x1f45},
  {0x1f48, 0x1f4d}, {0x1f50, 0x1f57}, {0x1f59, 0x1f59}, {0x1f5b, 0x1f5b}, {0x1f5d, 0x1f5d}, {0x1f5f, 0x1f7d}, {0x1f80, 0x1fb4}, {0x1fb6, 0x1fbc},
  {0x1fbe, 0x1fbe}, {0x1fc2, 0x1fc4}, {0x1fc6, 0x1fcc}, {0x1fd0, 0x1fd3}, {0x1fd6, 0x1fdb}, {0x1fe0, 0x1fec}, {0x1ff2, 0x1ff4}, {0x1ff6, 0x1ffc},
  {0x2071, 0x2071}, {0x207f, 0x207f}, {0x2090, 0x209c}, {0x2102, 0x2102}, {0x2107, 0x2107}, {0x210a, 0x2113}, {0x2115, 0x2115}, {0x2119, 0x211d},
  {0x2124, 0x2124}, {0x2126, 0x2126}, {0x2128, 0x2128}, {0x212a, 0x212d}, {0x212f, 0x2139}, {0x213c, 0x213f}, {0x2145, 0x2149}, {0x214e, 0x214e},
  {0x2183, 0x2184}, {0x2c00, 0x2ce4}, {0x2ceb, 0x2cee}, {0x2cf2, 0x2cf3}, {0x2d00, 0x2d25}, {0x2d27, 0x2d27}, {0x2d2d, 0x2d2d}, {0x2d30, 0x2d67},
  {0x2d6f, 0x2d6f}, {0x2d80, 0x2d96}, {0x2da0, 0x2da6}, {0x2da8, 0x2dae}, {0x2db0, 0x2db6}, {0x2db8, 0x2dbe}, {0x2dc0, 0x2dc6}, {0x2dc8, 0x2dce},
  {0x2dd0, 0x2dd6}, {0x2dd8, 0x2dde}, {0x2e2f, 0x2e2f}, {0x3005, 0x3006}, {0x3031, 0x3035}, {0x303b, 0x303c}, {0x3041, 0x3096}, {0x309d, 0x309f},
  {0x30a1, 0x30fa}, {0x30fc, 0x30ff}, {0x3105, 0x312f}, {0x3131, 0x318e}, {0x31a0, 0x31bf}, {0x31f0, 0x31ff}, {0x3400, 0x4dbf}, {0x4e00, 0x9ffc},
  {0x9fff, 0xa48c}, {0xa4d0, 0xa4fd}, {0xa500, 0xa60c}, {0xa610, 0xa62b}, {0xa640, 0xa66e}, {0xa67f, 0xa69d}, {0xa6a0, 0xa6e5}, {0xa717, 0xa71f},
  {0xa722, 0xa788}, {0xa78b, 0xa7ca}, {0xa7d0, 0xa7d1}, {0xa7d3, 0xa7d3}, {0xa7d5, 0xa7d9}, {0xa7f2, 0xa801}, {0xa803, 0xa805}, {0xa807, 0xa80a},
  {0xa80c, 0xa822}, {0xa840, 0xa873}, {0xa882, 0xa8b3}, {0xa8d0, 0xa8d9}, {0xa8f2, 0xa8f7}, {0xa8fb, 0xa8fb}, {0xa8fd, 0xa8fe}, {0xa900, 0xa925},
  {0xa930, 0xa946}, {0xa960, 0xa97c}, {0xa984, 0xa9b2}, {0xa9cf, 0xa9d9}, {0xa9e0, 0xa9e4}, {0xa9e6, 0xa9fe}, {0xaa00, 0xaa28}, {0xaa40, 0xaa42},
  {0xaa44, 0xaa4b}, {0xaa50, 0xaa59}, {0xaa60, 0xaa76}, {0xaa7a, 0xaa7a}, {0xaa7e, 0xaaaf}, {0xaab1, 0xaab1}, {0xaab5, 0xaab6}, {0xaab9, 0xaabd},
  {0xaac0, 0xaac0}, {0xaac2, 0xaac2}, {0xaadb, 0xaadd}, {0xaae0, 0xaaea}, {0xaaf2, 0xaaf4}, {0xab01, 0xab06}, {0xab09, 0xab0e}, {0xab11, 0xab16},
  {0xab20, 0xab26}, {0xab28, 0xab2e}, {0xab30, 0xab5a}, {0xab5c, 0xab69}, {0xab70, 0xabe2}, {0xabf0, 0xabf9}, {0xac00, 0xd7a3}, {0xd7b0, 0xd7c6},
  {0xd7cb, 0xd7fb}, {0xf900, 0xfa6d}, {0xfa70, 0xfad9}, {0xfb00, 0xfb06}, {0xfb13, 0xfb17}, {0xfb1d, 0xfb1d}, {0xfb1f, 0xfb28}, {0xfb2a, 0xfb36},
  {0xfb38, 0xfb3c}, {0xfb3e, 0xfb3e}, {0xfb40, 0xfb41}, {0xfb43, 0xfb44}, {0xfb46, 0xfbb1}, {0xfbd3, 0xfd3d}, {0xfd50, 0xfd8f}, {0xfd92, 0xfdc7},
  {0xfdf0, 0xfdfb}, {0xfe70, 0xfe74}, {0xfe76, 0xfefc}, {0xff10, 0xff19}, {0xff21, 0xff3a}, {0xff41, 0xff5a}, {0xff66, 0xffbe}, {0xffc2, 0xffc7},
  {0xffca, 0xffcf}, {0xffd2, 0xffd7}, {0xffda, 0xffdc}, {0x10000, 0x1000b}, {0x1000d, 0x10026}, {0x10028, 0x1003a}, {0x1003c, 0x1003d}, {0x1003f, 0x1004d},
  {0x10050, 0x1005d}, {0x10080, 0x100fa}, {0x10280, 0x1029c}, {0x102a0, 0x102d0}, {0x10300, 0x1031f}, {0x1032d, 0x10340}, {0x10342, 0x10349}, {0x10350, 0x10375},
  {0x10380, 0x1039d}, {0x103a0, 0x103c3}, {0x103c8, 0x103cf}, {0x10400, 0x1049d}, {0x104a0, 0x104a9}, {0x104b0, 0x104d3}, {0x104d8, 0x104fb}, {0x10500, 0x10527},
  {0x10530, 0x10563}, {0x10570, 0x1057a}, {0x1057c, 0x1058a}, {0x1058c, 0x10592}, {0x10594, 0x10595}, {0x10597, 0x105a1}, {0x105a3, 0x105b1}, {0x105b3, 0x105b9},
  {0x105bb, 0x105bc}, {0x10600, 0x10736}, {0x10740, 0x10755}, {0x10760, 0x10767}, {0x10780, 0x10785}, {0x10787, 0x107b0}, {0x107b2, 0x107ba}, {0x10800, 0x10805},
  {0x10808, 0x10808}, {0x1080a, 0x10835}, {0x10837, 0x10838}, {0x1083c, 0x1083c}, {0x1083f, 0x10855}, {0x10860, 0x10876}, {0x10880, 0x1089e}, {0x108e0, 0x108f2},
  {0x108f4, 0x108f5}, {0x10900, 0x10915}, {0x10920, 0x10939}, {0x10980, 0x109b7}, {0x109be, 0x109bf}, {0x10a00, 0x10a00}, {0x10a10, 0x10a13}, {0x10a15, 0x10a17},
  {0x10a19, 0x10a35}, {0x10a60, 0x10a7c}, {0x10a80, 0x10a9c}, {0x10ac0, 0x10ac7}, {0x10ac9, 0x10ae4}, {0x10b00, 0x10b35}, {0x10b40, 0x10b55}, {0x10b60, 0x10b72},
  {0x10b80, 0x10b91}, {0x10c00, 0x10c48}, {0x10c80, 0x10cb2}, {0x10cc0, 0x10cf2}, {0x10d00, 0x10d23}, {0x10e80, 0x10ea9}, {0x10eb0, 0x10eb1}, {0x10f00, 0x10f1c},
  {0x10f27, 0x10f27}, {0x10f30, 0x10f45}, {0x10fb0, 0x10fc4}, {0x10fe0, 0x10ff6}, {0x11003, 0x11037}, {0x11083, 0x110af}, {0x110d0, 0x110e8}, {0x11103, 0x11126},
  {0x11144, 0x11144}, {0x11147, 0x11147}, {0x11150, 0x11172}, {0x11176, 0x11176}, {0x11183, 0x111b2}, {0x111c1, 0x111c4}, {0x111da, 0x111da}, {0x111dc, 0x111dc},
  {0x11200, 0x11211}, {0x11213, 0x1122b}, {0x11280, 0x11286}, {0x11288, 0x11288}, {0x1128a, 0x1128d}, {0x1128f, 0x1129d}, {0x1129f, 0x112a8}, {0x112b0, 0x112de},
  {0x11305, 0x1130c}, {0x1130f, 0x11310}, {0x11313, 0x11328}, {0x1132a, 0x11330}, {0x11332, 0x11333}, {0x11335, 0x11339}, {0x1133d, 0x1133d}, {0x11350, 0x11350},
  {0x1135d, 0x11361}, {0x11400, 0x11434}, {0x11447, 0x1144a}, {0x1145f, 0x11461}, {0x11480, 0x114af}, {0x114c4, 0x114c5}, {0x114c7, 0x114c7}, {0x11580, 0x115ae},
  {0x115d8, 0x115db}, {0x11600, 0x1162f}, {0x11644, 0x11644}, {0x11680, 0x116aa}, {0x116b8, 0x116b8}, {0x11700, 0x1171a}, {0x11800, 0x1182b}, {0x118a0, 0x118df},
  {0x118ff, 0x11906}, {0x11909, 0x11909}, {0x1190c, 0x11913}, {0x11915, 0x11916}, {0x11918, 0x1192f}, {0x1193f, 0x1193f}, {0x11941, 0x11941}, {0x119a0, 0x119a7},
  {0x119aa, 0x119d0}, {0x119e1, 0x119e1}, {0x119e3, 0x119e3}, {0x11a00, 0x11a00}, {0x11a0b, 0x11a32}, {0x11a3a, 0x11a3a}, {0x11a50, 0x11a50}, {0x11a5c, 0x11a89},
  {0x11a9d, 0x11a9d}, {0x11ac0, 0x11af8}, {0x11c00, 0x11c08}, {0x11c0a, 0x11c2e}, {0x11c40, 0x11c40}, {0x11c72, 0x11c8f}, {0x11d00, 0x11d06}, {0x11d08, 0x11d09},
  {0x11d0b, 0x11d30}, {0x11d46, 0x11d46}, {0x11d60, 0x11d65}, {0x11d67, 0x11d68}, {0x11d6a, 0x11d89}, {0x11d98, 0x11d98}, {0x11ee0, 0x11ef2}, {0x11fb0, 0x11fb0},
  {0x12000, 0x12399}, {0x12480, 0x12543}, {0x13000, 0x1342e}, {0x14400, 0x14646}, {0x16800, 0x16a38}, {0x16a40, 0x16a5e}, {0x16ad0, 0x16aed}, {0x16b00, 0x16b2f},
  {0x16b40, 0x16b43}, {0x16b63, 0x16b77}, {0x16b7d, 0x16b8f}, {0x16e40, 0x16e7f}, {0x16f00, 0x16f4a}, {0x16f50, 0x16f50}, {0x16f93, 0x16f9f}, {0x16fe0, 0x16fe1},
  {0x16fe3, 0x16fe3}, {0x17000, 0x187f7}, {0x18800, 0x18cd5}, {0x18d00, 0x18d08}, {0x1b000, 0x1b11e}, {0x1b150, 0x1b152}, {0x1b164, 0x1b167}, {0x1b170, 0x1b2fb},
  {0x1bc00, 0x1bc6a}, {0x1bc70, 0x1bc7c}, {0x1bc80, 0x1bc88}, {0x1bc90, 0x1bc99}, {0x1d400, 0x1d454}, {0x1d456, 0x1d49c}, {0x1d49e, 0x1d49f}, {0x1d4a2, 0x1d4a2},
  {0x1d4a5, 0x1d4a6}, {0x1d4a9, 0x1d4ac}, {0x1d4ae, 0x1d4b9}, {0x1d4bb, 0x1d4bb}, {0x1d4bd, 0x1d4c3}, {0x1d4c5, 0x1d505}, {0x1d507, 0x1d50a}, {0x1d50d, 0x1d514},
  {0x1d516, 0x1d51c}, {0x1d51e, 0x1d539}, {0x1d53b, 0x1d53e}, {0x1d540, 0x1d544}, {0x1d546, 0x1d546}, {0x1d54a, 0x1d550}, {0x1d552, 0x1d6a5}, {0x1d6a8, 0x1d6c0},
  {0x1d6c2, 0x1d6da}, {0x1d6dc, 0x1d6fa}, {0x1d6fc, 0x1d714}, {0x1d716, 0x1d734}, {0x1d736, 0x1d74e}, {0x1d750, 0x1d76e}, {0x1d770, 0x1d788}, {0x1d78a, 0x1d7a8},
  {0x1d7aa, 0x1d7c2}, {0x1d7c4, 0x1d7cb}, {0x1e100, 0x1e12c}, {0x1e137, 0x1e13d}, {0x1e14e, 0x1e14e}, {0x1e2c0, 0x1e2eb}, {0x1e800, 0x1e8c4}, {0x1e900, 0x1e943},
  {0x1e94b, 0x1e94b}, {0x1ee00, 0x1ee03}, {0x1ee05, 0x1ee1f}, {0x1ee21, 0x1ee22}, {0x1ee24, 0x1ee24}, {0x1ee27, 0x1ee27}, {0x1ee29, 0x1ee32}, {0x1ee34, 0x1ee37},
  {0x1ee39, 0x1ee39}, {0x1ee3b, 0x1ee3b}, {0x1ee42, 0x1ee42}, {0x1ee47, 0x1ee47}, {0x1ee49, 0x1ee49}, {0x1ee4b, 0x1ee4b}, {0x1ee4d, 0x1ee4f}, {0x1ee51, 0x1ee52},
  {0x1ee54, 0x1ee54}, {0x1ee57, 0x1ee57}, {0x1ee59, 0x1ee59}, {0x1ee5b, 0x1ee5b}, {0x1ee5d, 0x1ee5d}, {0x1ee5f, 0x1ee5f}, {0x1ee61, 0x1ee62}, {0x1ee64, 0x1ee64},
  {0x1ee67, 0x1ee6a}, {0x1ee6c, 0x1ee72}, {0x1ee74, 0x1ee77}, {0x1ee79, 0x1ee7c}, {0x1ee7e, 0x1ee7e}, {0x1ee80, 0x1ee89}, {0x1ee8b, 0x1ee9b}, {0x1eea1, 0x1eea3},
  {0x1eea5, 0x1eea9}, {0x1eeab, 0x1eebb}, {0x20000, 0x2a6dd}, {0x2a700, 0x2b734}, {0x2b740, 0x2b81d}, {0x2b820, 0x2cea1}, {0x2ceb0, 0x2ebe0}, {0x2f800, 0x2fa1d},
  {0x30000, 0x3134a},
};

static bool ts_lex(TSLexer *lexer, TSStateId state) {
  START_LEXER();
  eof = lexer->eof(lexer);
  switch (state) {
    case 0:
      if (eof) ADVANCE(310);
      ADVANCE_MAP(
        '!', 368,
        '#', 7,
        '%', 391,
        '&', 358,
        '\'', 509,
        '(', 329,
        ')', 331,
        '*', 323,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 347,
        '/', 390,
        '0', 505,
        ':', 319,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 360,
        '@', 500,
        '[', 320,
        '\\', 296,
        ']', 321,
        'a', 531,
        'b', 631,
        'c', 617,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        'r', 566,
        's', 543,
        't', 517,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(308);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(506);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 1:
      ADVANCE_MAP(
        '!', 368,
        '%', 391,
        '&', 358,
        '\'', 509,
        '(', 329,
        ')', 331,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 347,
        '/', 390,
        '0', 505,
        ':', 319,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 360,
        '@', 317,
        '[', 320,
        ']', 321,
        'a', 531,
        'b', 631,
        'c', 617,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        'r', 566,
        's', 543,
        't', 517,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(1);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(506);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 2:
      ADVANCE_MAP(
        '!', 368,
        '%', 391,
        '&', 358,
        '(', 329,
        ')', 331,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 346,
        '/', 390,
        ':', 319,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 360,
        '@', 317,
        '[', 320,
        ']', 321,
        'a', 531,
        'c', 621,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        's', 544,
        't', 518,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(2);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 3:
      ADVANCE_MAP(
        '!', 368,
        '%', 391,
        '&', 8,
        '\'', 509,
        '(', 329,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 388,
        '.', 347,
        '/', 390,
        '0', 505,
        ':', 30,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 25,
        '@', 500,
        '[', 320,
        'a', 531,
        'b', 631,
        'c', 617,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        'r', 566,
        's', 543,
        't', 517,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(4);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(506);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 4:
      ADVANCE_MAP(
        '!', 368,
        '%', 391,
        '&', 8,
        '\'', 509,
        '(', 329,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 388,
        '.', 347,
        '/', 390,
        '0', 505,
        ':', 30,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 25,
        '@', 317,
        '[', 320,
        'a', 531,
        'b', 631,
        'c', 617,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        'r', 566,
        's', 543,
        't', 517,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(4);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(506);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 5:
      ADVANCE_MAP(
        '!', 368,
        '%', 391,
        '&', 8,
        '(', 329,
        ')', 331,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 346,
        '/', 390,
        ':', 30,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 25,
        '@', 500,
        '[', 320,
        ']', 321,
        'a', 531,
        'c', 621,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        's', 544,
        't', 518,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(6);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 6:
      ADVANCE_MAP(
        '!', 368,
        '%', 391,
        '&', 8,
        '(', 329,
        ')', 331,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 346,
        '/', 390,
        ':', 30,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 25,
        '@', 317,
        '[', 320,
        ']', 321,
        'a', 531,
        'c', 621,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        's', 544,
        't', 518,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(6);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 7:
      if (lookahead == '!') ADVANCE(311);
      END_STATE();
    case 8:
      if (lookahead == '&') ADVANCE(369);
      END_STATE();
    case 9:
      ADVANCE_MAP(
        '&', 357,
        '(', 329,
        ')', 331,
        '*', 361,
        ',', 330,
        '-', 32,
        '.', 345,
        '/', 19,
        ':', 318,
        ';', 327,
        '<', 337,
        '=', 324,
        '>', 339,
        '?', 359,
        '@', 317,
        '[', 320,
        ']', 321,
        'a', 694,
        'c', 770,
        'd', 681,
        'e', 817,
        'f', 735,
        'g', 717,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 705,
        't', 680,
        'v', 678,
        '{', 326,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(9);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 10:
      ADVANCE_MAP(
        '&', 357,
        '(', 329,
        ')', 331,
        ',', 330,
        '-', 32,
        '.', 345,
        '/', 19,
        ':', 318,
        ';', 327,
        '<', 337,
        '=', 324,
        '>', 339,
        '?', 359,
        '@', 317,
        ']', 321,
        '{', 326,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(10);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 11:
      ADVANCE_MAP(
        '&', 357,
        '(', 329,
        ')', 331,
        ',', 330,
        '-', 32,
        '.', 345,
        '/', 19,
        '=', 324,
        '>', 339,
        '?', 359,
        '@', 317,
        ']', 321,
        'a', 532,
        'c', 621,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        's', 544,
        't', 518,
        'v', 514,
        '{', 326,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(11);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 12:
      ADVANCE_MAP(
        '&', 357,
        '(', 329,
        '.', 345,
        '/', 19,
        ':', 318,
        '<', 337,
        '=', 324,
        '?', 359,
        '@', 317,
        'a', 183,
        'c', 258,
        'd', 170,
        'e', 300,
        'f', 222,
        'g', 194,
        'i', 241,
        'l', 171,
        'n', 256,
        'o', 262,
        'p', 265,
        's', 195,
        't', 172,
        'v', 168,
        '{', 326,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(12);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          lookahead == 'b') ADVANCE(307);
      END_STATE();
    case 13:
      ADVANCE_MAP(
        '(', 329,
        ')', 331,
        ',', 330,
        '-', 32,
        '.', 345,
        '/', 19,
        ':', 30,
        ';', 327,
        '<', 337,
        '=', 324,
        '>', 339,
        '?', 24,
        '@', 317,
        ']', 321,
        'a', 532,
        'c', 621,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        's', 544,
        't', 518,
        'v', 514,
        '{', 326,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(13);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 14:
      ADVANCE_MAP(
        '(', 329,
        '.', 345,
        '/', 19,
        ':', 318,
        '<', 337,
        '@', 317,
        'a', 48,
        'c', 121,
        'd', 36,
        'e', 164,
        'f', 87,
        'g', 71,
        'i', 106,
        'l', 38,
        'n', 126,
        'o', 127,
        'p', 130,
        's', 59,
        't', 35,
        'v', 33,
        '{', 326,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(14);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 15:
      ADVANCE_MAP(
        '(', 329,
        '/', 19,
        ':', 318,
        '<', 337,
        '@', 317,
        'a', 694,
        'c', 770,
        'd', 681,
        'e', 817,
        'f', 735,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 723,
        't', 680,
        'v', 678,
        '{', 326,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(15);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 16:
      ADVANCE_MAP(
        '(', 329,
        '/', 19,
        '@', 317,
        'a', 694,
        'c', 770,
        'd', 681,
        'e', 817,
        'f', 735,
        'g', 717,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 723,
        't', 680,
        'v', 678,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(16);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 17:
      ADVANCE_MAP(
        '(', 329,
        '/', 19,
        '@', 317,
        'a', 694,
        'c', 770,
        'd', 681,
        'e', 817,
        'f', 735,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 705,
        't', 680,
        'v', 678,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(17);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 18:
      if (lookahead == '(') ADVANCE(329);
      if (lookahead == '/') ADVANCE(19);
      if (lookahead == '[') ADVANCE(320);
      if (lookahead == 'g') ADVANCE(717);
      if (lookahead == 's') ADVANCE(724);
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(18);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 19:
      if (lookahead == '*') ADVANCE(22);
      if (lookahead == '/') ADVANCE(493);
      END_STATE();
    case 20:
      if (lookahead == '*') ADVANCE(22);
      if (lookahead == '/') ADVANCE(493);
      if (lookahead == '=') ADVANCE(379);
      END_STATE();
    case 21:
      if (lookahead == '*') ADVANCE(21);
      if (lookahead == '/') ADVANCE(494);
      if (lookahead != 0) ADVANCE(22);
      END_STATE();
    case 22:
      if (lookahead == '*') ADVANCE(21);
      if (lookahead != 0) ADVANCE(22);
      END_STATE();
    case 23:
      ADVANCE_MAP(
        '*', 322,
        '/', 19,
        'a', 694,
        'c', 770,
        'd', 681,
        'e', 817,
        'f', 735,
        'g', 717,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 705,
        't', 680,
        'v', 678,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(27);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 24:
      if (lookahead == '.') ADVANCE(396);
      END_STATE();
    case 25:
      if (lookahead == '.') ADVANCE(396);
      if (lookahead == ':') ADVANCE(336);
      END_STATE();
    case 26:
      ADVANCE_MAP(
        '/', 19,
        '@', 317,
        'a', 694,
        'c', 775,
        'd', 681,
        'e', 817,
        'f', 735,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 723,
        't', 680,
        'v', 678,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(26);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 27:
      ADVANCE_MAP(
        '/', 19,
        'a', 694,
        'c', 770,
        'd', 681,
        'e', 817,
        'f', 735,
        'g', 717,
        'i', 754,
        'l', 684,
        'n', 776,
        'o', 777,
        'p', 780,
        's', 705,
        't', 680,
        'v', 678,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(27);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 28:
      if (lookahead == '/') ADVANCE(19);
      if (lookahead == 's') ADVANCE(813);
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(28);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 29:
      if (lookahead == '/') ADVANCE(511);
      if (lookahead == '\\') ADVANCE(296);
      if (lookahead == '\n' ||
          lookahead == '\r') SKIP(29);
      if (('\t' <= lookahead && lookahead <= '\f') ||
          lookahead == ' ') ADVANCE(512);
      if (lookahead != 0 &&
          lookahead != '\'') ADVANCE(510);
      END_STATE();
    case 30:
      if (lookahead == ':') ADVANCE(375);
      END_STATE();
    case 31:
      if (lookahead == '=') ADVANCE(380);
      END_STATE();
    case 32:
      if (lookahead == '>') ADVANCE(363);
      END_STATE();
    case 33:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(100);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 34:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(373);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 35:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(86);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 36:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(153);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 37:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(103);
      if (lookahead == 't') ADVANCE(355);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 38:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(156);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 39:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(96);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 40:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(97);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 41:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(132);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 42:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(98);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 43:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(99);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 44:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(154);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 45:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(155);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 46:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(157);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 47:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(53);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 48:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'b') ADVANCE(142);
      if (lookahead == 'c') ADVANCE(145);
      if (lookahead == 'n') ADVANCE(110);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 49:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'b') ADVANCE(101);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 50:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(423);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 51:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(439);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 52:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(148);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 53:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(150);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 54:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(158);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 55:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(399);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 56:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(334);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 57:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(435);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 58:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(68);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 59:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(37);
      if (lookahead == 'u') ADVANCE(140);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 60:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(108);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 61:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(135);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 62:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(52);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 63:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(55);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 64:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(411);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 65:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(451);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 66:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(427);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 67:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(479);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 68:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(415);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 69:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(483);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 70:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(166);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 71:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(146);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 72:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(138);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 73:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(51);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 74:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(131);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 75:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(57);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 76:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(111);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 77:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(54);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 78:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(91);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 79:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(139);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 80:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'f') ADVANCE(83);
      if (lookahead == 'l') ADVANCE(90);
      if (lookahead == 'n') ADVANCE(74);
      if (lookahead == 't') ADVANCE(79);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 81:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'g') ADVANCE(475);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 82:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(163);
      if (lookahead == 'o') ADVANCE(159);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 83:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(165);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 84:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(50);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 85:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(58);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 86:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(102);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 87:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(112);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 88:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(113);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 89:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(125);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 90:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(117);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 91:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(114);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 92:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(151);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 93:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(118);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 94:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(119);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 95:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(120);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 96:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(467);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 97:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(491);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 98:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(455);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 99:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(431);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 100:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(162);
      if (lookahead == 'r') ADVANCE(41);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 101:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(84);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 102:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(137);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 103:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(63);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 104:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(93);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 105:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(94);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 106:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(80);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 107:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(143);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 108:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(471);
      if (lookahead == 'r') ADVANCE(44);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 109:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(403);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 110:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(123);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 111:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(56);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 112:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(39);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 113:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(104);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 114:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(92);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 115:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(42);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 116:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(43);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 117:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(65);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 118:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(67);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 119:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(69);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 120:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(105);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 121:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(107);
      if (lookahead == 'r') ADVANCE(122);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 122:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(141);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 123:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(160);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 124:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(133);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 125:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(109);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 126:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(88);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 127:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(60);
      if (lookahead == 'v') ADVANCE(61);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 128:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(62);
      if (lookahead == 't') ADVANCE(72);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 129:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(76);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 130:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(82);
      if (lookahead == 'u') ADVANCE(49);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 131:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(407);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 132:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(81);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 133:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(443);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 134:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(85);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 135:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(134);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 136:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(47);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 137:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(73);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 138:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(115);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 139:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(116);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 140:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(129);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 141:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(144);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 142:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(152);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 143:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(147);
      if (lookahead == 't') ADVANCE(70);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 144:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(95);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 145:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(161);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 146:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(351);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 147:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(459);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 148:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(487);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 149:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(343);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 150:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(463);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 151:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(419);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 152:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(136);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 153:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(34);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 154:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(124);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 155:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(89);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 156:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(78);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 157:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(66);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 158:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(75);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 159:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(77);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 160:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(45);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 161:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'u') ADVANCE(40);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 162:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'u') ADVANCE(64);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 163:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'v') ADVANCE(46);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 164:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'x') ADVANCE(128);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 165:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'x') ADVANCE(447);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 166:
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'x') ADVANCE(149);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 167:
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 168:
      if (lookahead == 'a') ADVANCE(235);
      END_STATE();
    case 169:
      if (lookahead == 'a') ADVANCE(371);
      END_STATE();
    case 170:
      if (lookahead == 'a') ADVANCE(288);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('b' <= lookahead && lookahead <= 'f')) ADVANCE(306);
      END_STATE();
    case 171:
      if (lookahead == 'a') ADVANCE(290);
      END_STATE();
    case 172:
      if (lookahead == 'a') ADVANCE(221);
      END_STATE();
    case 173:
      if (lookahead == 'a') ADVANCE(238);
      if (lookahead == 't') ADVANCE(353);
      END_STATE();
    case 174:
      if (lookahead == 'a') ADVANCE(231);
      END_STATE();
    case 175:
      if (lookahead == 'a') ADVANCE(232);
      END_STATE();
    case 176:
      if (lookahead == 'a') ADVANCE(289);
      END_STATE();
    case 177:
      if (lookahead == 'a') ADVANCE(267);
      END_STATE();
    case 178:
      if (lookahead == 'a') ADVANCE(233);
      END_STATE();
    case 179:
      if (lookahead == 'a') ADVANCE(291);
      END_STATE();
    case 180:
      if (lookahead == 'a') ADVANCE(234);
      END_STATE();
    case 181:
      if (lookahead == 'a') ADVANCE(188);
      END_STATE();
    case 182:
      if (lookahead == 'a') ADVANCE(292);
      END_STATE();
    case 183:
      if (lookahead == 'b') ADVANCE(276);
      if (lookahead == 'c') ADVANCE(280);
      if (lookahead == 'n') ADVANCE(245);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(306);
      END_STATE();
    case 184:
      if (lookahead == 'b') ADVANCE(236);
      END_STATE();
    case 185:
      if (lookahead == 'c') ADVANCE(421);
      END_STATE();
    case 186:
      if (lookahead == 'c') ADVANCE(437);
      END_STATE();
    case 187:
      if (lookahead == 'c') ADVANCE(283);
      END_STATE();
    case 188:
      if (lookahead == 'c') ADVANCE(285);
      END_STATE();
    case 189:
      if (lookahead == 'c') ADVANCE(293);
      END_STATE();
    case 190:
      if (lookahead == 'd') ADVANCE(397);
      END_STATE();
    case 191:
      if (lookahead == 'd') ADVANCE(332);
      END_STATE();
    case 192:
      if (lookahead == 'd') ADVANCE(433);
      END_STATE();
    case 193:
      if (lookahead == 'd') ADVANCE(204);
      END_STATE();
    case 194:
      if (lookahead == 'e') ADVANCE(281);
      END_STATE();
    case 195:
      if (lookahead == 'e') ADVANCE(173);
      if (lookahead == 'u') ADVANCE(275);
      END_STATE();
    case 196:
      if (lookahead == 'e') ADVANCE(243);
      END_STATE();
    case 197:
      if (lookahead == 'e') ADVANCE(270);
      END_STATE();
    case 198:
      if (lookahead == 'e') ADVANCE(187);
      END_STATE();
    case 199:
      if (lookahead == 'e') ADVANCE(190);
      END_STATE();
    case 200:
      if (lookahead == 'e') ADVANCE(409);
      END_STATE();
    case 201:
      if (lookahead == 'e') ADVANCE(449);
      END_STATE();
    case 202:
      if (lookahead == 'e') ADVANCE(425);
      END_STATE();
    case 203:
      if (lookahead == 'e') ADVANCE(477);
      END_STATE();
    case 204:
      if (lookahead == 'e') ADVANCE(413);
      END_STATE();
    case 205:
      if (lookahead == 'e') ADVANCE(481);
      END_STATE();
    case 206:
      if (lookahead == 'e') ADVANCE(302);
      END_STATE();
    case 207:
      if (lookahead == 'e') ADVANCE(273);
      END_STATE();
    case 208:
      if (lookahead == 'e') ADVANCE(186);
      END_STATE();
    case 209:
      if (lookahead == 'e') ADVANCE(266);
      END_STATE();
    case 210:
      if (lookahead == 'e') ADVANCE(192);
      END_STATE();
    case 211:
      if (lookahead == 'e') ADVANCE(246);
      END_STATE();
    case 212:
      if (lookahead == 'e') ADVANCE(189);
      END_STATE();
    case 213:
      if (lookahead == 'e') ADVANCE(226);
      END_STATE();
    case 214:
      if (lookahead == 'e') ADVANCE(274);
      END_STATE();
    case 215:
      if (lookahead == 'f') ADVANCE(218);
      if (lookahead == 'l') ADVANCE(225);
      if (lookahead == 'n') ADVANCE(209);
      if (lookahead == 't') ADVANCE(214);
      END_STATE();
    case 216:
      if (lookahead == 'g') ADVANCE(473);
      END_STATE();
    case 217:
      if (lookahead == 'i') ADVANCE(299);
      if (lookahead == 'o') ADVANCE(294);
      END_STATE();
    case 218:
      if (lookahead == 'i') ADVANCE(301);
      END_STATE();
    case 219:
      if (lookahead == 'i') ADVANCE(185);
      END_STATE();
    case 220:
      if (lookahead == 'i') ADVANCE(193);
      END_STATE();
    case 221:
      if (lookahead == 'i') ADVANCE(237);
      END_STATE();
    case 222:
      if (lookahead == 'i') ADVANCE(247);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(306);
      END_STATE();
    case 223:
      if (lookahead == 'i') ADVANCE(248);
      END_STATE();
    case 224:
      if (lookahead == 'i') ADVANCE(261);
      END_STATE();
    case 225:
      if (lookahead == 'i') ADVANCE(252);
      END_STATE();
    case 226:
      if (lookahead == 'i') ADVANCE(249);
      END_STATE();
    case 227:
      if (lookahead == 'i') ADVANCE(286);
      END_STATE();
    case 228:
      if (lookahead == 'i') ADVANCE(253);
      END_STATE();
    case 229:
      if (lookahead == 'i') ADVANCE(254);
      END_STATE();
    case 230:
      if (lookahead == 'i') ADVANCE(255);
      END_STATE();
    case 231:
      if (lookahead == 'l') ADVANCE(465);
      END_STATE();
    case 232:
      if (lookahead == 'l') ADVANCE(489);
      END_STATE();
    case 233:
      if (lookahead == 'l') ADVANCE(453);
      END_STATE();
    case 234:
      if (lookahead == 'l') ADVANCE(429);
      END_STATE();
    case 235:
      if (lookahead == 'l') ADVANCE(298);
      if (lookahead == 'r') ADVANCE(177);
      END_STATE();
    case 236:
      if (lookahead == 'l') ADVANCE(219);
      END_STATE();
    case 237:
      if (lookahead == 'l') ADVANCE(272);
      END_STATE();
    case 238:
      if (lookahead == 'l') ADVANCE(199);
      END_STATE();
    case 239:
      if (lookahead == 'l') ADVANCE(228);
      END_STATE();
    case 240:
      if (lookahead == 'l') ADVANCE(229);
      END_STATE();
    case 241:
      if (lookahead == 'n') ADVANCE(215);
      END_STATE();
    case 242:
      if (lookahead == 'n') ADVANCE(278);
      END_STATE();
    case 243:
      if (lookahead == 'n') ADVANCE(469);
      if (lookahead == 'r') ADVANCE(176);
      END_STATE();
    case 244:
      if (lookahead == 'n') ADVANCE(401);
      END_STATE();
    case 245:
      if (lookahead == 'n') ADVANCE(259);
      END_STATE();
    case 246:
      if (lookahead == 'n') ADVANCE(191);
      END_STATE();
    case 247:
      if (lookahead == 'n') ADVANCE(174);
      END_STATE();
    case 248:
      if (lookahead == 'n') ADVANCE(239);
      END_STATE();
    case 249:
      if (lookahead == 'n') ADVANCE(227);
      END_STATE();
    case 250:
      if (lookahead == 'n') ADVANCE(178);
      END_STATE();
    case 251:
      if (lookahead == 'n') ADVANCE(180);
      END_STATE();
    case 252:
      if (lookahead == 'n') ADVANCE(201);
      END_STATE();
    case 253:
      if (lookahead == 'n') ADVANCE(203);
      END_STATE();
    case 254:
      if (lookahead == 'n') ADVANCE(205);
      END_STATE();
    case 255:
      if (lookahead == 'n') ADVANCE(240);
      END_STATE();
    case 256:
      if (lookahead == 'o') ADVANCE(223);
      END_STATE();
    case 257:
      if (lookahead == 'o') ADVANCE(277);
      END_STATE();
    case 258:
      if (lookahead == 'o') ADVANCE(242);
      if (lookahead == 'r') ADVANCE(257);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(306);
      END_STATE();
    case 259:
      if (lookahead == 'o') ADVANCE(295);
      END_STATE();
    case 260:
      if (lookahead == 'o') ADVANCE(268);
      END_STATE();
    case 261:
      if (lookahead == 'o') ADVANCE(244);
      END_STATE();
    case 262:
      if (lookahead == 'p') ADVANCE(196);
      if (lookahead == 'v') ADVANCE(197);
      END_STATE();
    case 263:
      if (lookahead == 'p') ADVANCE(198);
      if (lookahead == 't') ADVANCE(207);
      END_STATE();
    case 264:
      if (lookahead == 'p') ADVANCE(211);
      END_STATE();
    case 265:
      if (lookahead == 'r') ADVANCE(217);
      if (lookahead == 'u') ADVANCE(184);
      END_STATE();
    case 266:
      if (lookahead == 'r') ADVANCE(405);
      END_STATE();
    case 267:
      if (lookahead == 'r') ADVANCE(216);
      END_STATE();
    case 268:
      if (lookahead == 'r') ADVANCE(441);
      END_STATE();
    case 269:
      if (lookahead == 'r') ADVANCE(220);
      END_STATE();
    case 270:
      if (lookahead == 'r') ADVANCE(269);
      END_STATE();
    case 271:
      if (lookahead == 'r') ADVANCE(181);
      END_STATE();
    case 272:
      if (lookahead == 'r') ADVANCE(208);
      END_STATE();
    case 273:
      if (lookahead == 'r') ADVANCE(250);
      END_STATE();
    case 274:
      if (lookahead == 'r') ADVANCE(251);
      END_STATE();
    case 275:
      if (lookahead == 's') ADVANCE(264);
      END_STATE();
    case 276:
      if (lookahead == 's') ADVANCE(287);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(305);
      END_STATE();
    case 277:
      if (lookahead == 's') ADVANCE(279);
      END_STATE();
    case 278:
      if (lookahead == 's') ADVANCE(282);
      if (lookahead == 't') ADVANCE(206);
      END_STATE();
    case 279:
      if (lookahead == 's') ADVANCE(230);
      END_STATE();
    case 280:
      if (lookahead == 't') ADVANCE(297);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(305);
      END_STATE();
    case 281:
      if (lookahead == 't') ADVANCE(349);
      END_STATE();
    case 282:
      if (lookahead == 't') ADVANCE(457);
      END_STATE();
    case 283:
      if (lookahead == 't') ADVANCE(485);
      END_STATE();
    case 284:
      if (lookahead == 't') ADVANCE(341);
      END_STATE();
    case 285:
      if (lookahead == 't') ADVANCE(461);
      END_STATE();
    case 286:
      if (lookahead == 't') ADVANCE(417);
      END_STATE();
    case 287:
      if (lookahead == 't') ADVANCE(271);
      END_STATE();
    case 288:
      if (lookahead == 't') ADVANCE(169);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(305);
      END_STATE();
    case 289:
      if (lookahead == 't') ADVANCE(260);
      END_STATE();
    case 290:
      if (lookahead == 't') ADVANCE(213);
      END_STATE();
    case 291:
      if (lookahead == 't') ADVANCE(224);
      END_STATE();
    case 292:
      if (lookahead == 't') ADVANCE(202);
      END_STATE();
    case 293:
      if (lookahead == 't') ADVANCE(210);
      END_STATE();
    case 294:
      if (lookahead == 't') ADVANCE(212);
      END_STATE();
    case 295:
      if (lookahead == 't') ADVANCE(179);
      END_STATE();
    case 296:
      ADVANCE_MAP(
        'u', 821,
        '"', 823,
        '$', 823,
        '\'', 823,
        '\\', 823,
        'b', 823,
        'n', 823,
        'r', 823,
        't', 823,
      );
      END_STATE();
    case 297:
      if (lookahead == 'u') ADVANCE(175);
      END_STATE();
    case 298:
      if (lookahead == 'u') ADVANCE(200);
      END_STATE();
    case 299:
      if (lookahead == 'v') ADVANCE(182);
      END_STATE();
    case 300:
      if (lookahead == 'x') ADVANCE(263);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(306);
      END_STATE();
    case 301:
      if (lookahead == 'x') ADVANCE(445);
      END_STATE();
    case 302:
      if (lookahead == 'x') ADVANCE(284);
      END_STATE();
    case 303:
      if (lookahead == '|') ADVANCE(370);
      END_STATE();
    case 304:
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(503);
      END_STATE();
    case 305:
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(822);
      END_STATE();
    case 306:
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(305);
      END_STATE();
    case 307:
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(306);
      END_STATE();
    case 308:
      if (eof) ADVANCE(310);
      ADVANCE_MAP(
        '!', 368,
        '#', 7,
        '%', 391,
        '&', 358,
        '\'', 509,
        '(', 329,
        ')', 331,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 347,
        '/', 390,
        '0', 505,
        ':', 319,
        ';', 327,
        '<', 338,
        '=', 325,
        '>', 340,
        '?', 360,
        '@', 317,
        '[', 320,
        '\\', 296,
        ']', 321,
        'a', 531,
        'b', 631,
        'c', 617,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        'r', 566,
        's', 543,
        't', 517,
        'v', 514,
        '{', 326,
        '|', 303,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(308);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(506);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 309:
      if (eof) ADVANCE(310);
      ADVANCE_MAP(
        '!', 367,
        '#', 7,
        '%', 31,
        '&', 357,
        '\'', 509,
        '(', 329,
        ')', 331,
        '*', 362,
        '+', 387,
        ',', 330,
        '-', 389,
        '.', 348,
        '/', 20,
        '0', 505,
        ':', 319,
        ';', 327,
        '<', 337,
        '=', 324,
        '>', 339,
        '?', 359,
        '@', 317,
        '[', 320,
        ']', 321,
        'a', 532,
        'b', 631,
        'c', 617,
        'd', 519,
        'e', 669,
        'f', 578,
        'g', 558,
        'i', 598,
        'l', 521,
        'n', 622,
        'o', 623,
        'p', 627,
        'r', 566,
        's', 543,
        't', 517,
        'v', 514,
        '{', 326,
        '}', 328,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(309);
      if (('1' <= lookahead && lookahead <= '9')) ADVANCE(506);
      if (('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('h' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_1, 635, lookahead)) ADVANCE(820);
      END_STATE();
    case 310:
      ACCEPT_TOKEN(ts_builtin_sym_end);
      END_STATE();
    case 311:
      ACCEPT_TOKEN(anon_sym_POUND_BANG);
      END_STATE();
    case 312:
      ACCEPT_TOKEN(aux_sym_shebang_line_token1);
      if (lookahead == '*') ADVANCE(314);
      if (lookahead == '/') ADVANCE(316);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\r') ADVANCE(316);
      END_STATE();
    case 313:
      ACCEPT_TOKEN(aux_sym_shebang_line_token1);
      if (lookahead == '*') ADVANCE(313);
      if (lookahead == '/') ADVANCE(316);
      if (lookahead == '\n' ||
          lookahead == '\r') ADVANCE(22);
      if (lookahead != 0) ADVANCE(314);
      END_STATE();
    case 314:
      ACCEPT_TOKEN(aux_sym_shebang_line_token1);
      if (lookahead == '*') ADVANCE(313);
      if (lookahead == '\n' ||
          lookahead == '\r') ADVANCE(22);
      if (lookahead != 0) ADVANCE(314);
      END_STATE();
    case 315:
      ACCEPT_TOKEN(aux_sym_shebang_line_token1);
      if (lookahead == '/') ADVANCE(312);
      if (lookahead == '\t' ||
          lookahead == 0x0b ||
          lookahead == '\f' ||
          lookahead == ' ') ADVANCE(315);
      if (lookahead != 0 &&
          (lookahead < '\t' || '\r' < lookahead)) ADVANCE(316);
      END_STATE();
    case 316:
      ACCEPT_TOKEN(aux_sym_shebang_line_token1);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\r') ADVANCE(316);
      END_STATE();
    case 317:
      ACCEPT_TOKEN(anon_sym_AT);
      END_STATE();
    case 318:
      ACCEPT_TOKEN(anon_sym_COLON);
      END_STATE();
    case 319:
      ACCEPT_TOKEN(anon_sym_COLON);
      if (lookahead == ':') ADVANCE(375);
      END_STATE();
    case 320:
      ACCEPT_TOKEN(anon_sym_LBRACK);
      END_STATE();
    case 321:
      ACCEPT_TOKEN(anon_sym_RBRACK);
      END_STATE();
    case 322:
      ACCEPT_TOKEN(sym_wildcard_import);
      END_STATE();
    case 323:
      ACCEPT_TOKEN(sym_wildcard_import);
      if (lookahead == '=') ADVANCE(378);
      END_STATE();
    case 324:
      ACCEPT_TOKEN(anon_sym_EQ);
      END_STATE();
    case 325:
      ACCEPT_TOKEN(anon_sym_EQ);
      if (lookahead == '=') ADVANCE(383);
      END_STATE();
    case 326:
      ACCEPT_TOKEN(anon_sym_LBRACE);
      END_STATE();
    case 327:
      ACCEPT_TOKEN(anon_sym_SEMI);
      END_STATE();
    case 328:
      ACCEPT_TOKEN(anon_sym_RBRACE);
      END_STATE();
    case 329:
      ACCEPT_TOKEN(anon_sym_LPAREN);
      END_STATE();
    case 330:
      ACCEPT_TOKEN(anon_sym_COMMA);
      END_STATE();
    case 331:
      ACCEPT_TOKEN(anon_sym_RPAREN);
      END_STATE();
    case 332:
      ACCEPT_TOKEN(anon_sym_suspend);
      END_STATE();
    case 333:
      ACCEPT_TOKEN(anon_sym_suspend);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 334:
      ACCEPT_TOKEN(anon_sym_suspend);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 335:
      ACCEPT_TOKEN(anon_sym_suspend);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 336:
      ACCEPT_TOKEN(anon_sym_QMARK_COLON);
      END_STATE();
    case 337:
      ACCEPT_TOKEN(anon_sym_LT);
      END_STATE();
    case 338:
      ACCEPT_TOKEN(anon_sym_LT);
      if (lookahead == '=') ADVANCE(385);
      END_STATE();
    case 339:
      ACCEPT_TOKEN(anon_sym_GT);
      END_STATE();
    case 340:
      ACCEPT_TOKEN(anon_sym_GT);
      if (lookahead == '=') ADVANCE(386);
      END_STATE();
    case 341:
      ACCEPT_TOKEN(anon_sym_context);
      END_STATE();
    case 342:
      ACCEPT_TOKEN(anon_sym_context);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 343:
      ACCEPT_TOKEN(anon_sym_context);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 344:
      ACCEPT_TOKEN(anon_sym_context);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 345:
      ACCEPT_TOKEN(anon_sym_DOT);
      END_STATE();
    case 346:
      ACCEPT_TOKEN(anon_sym_DOT);
      if (lookahead == '.') ADVANCE(365);
      END_STATE();
    case 347:
      ACCEPT_TOKEN(anon_sym_DOT);
      if (lookahead == '.') ADVANCE(365);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(503);
      END_STATE();
    case 348:
      ACCEPT_TOKEN(anon_sym_DOT);
      if (('0' <= lookahead && lookahead <= '9')) ADVANCE(503);
      END_STATE();
    case 349:
      ACCEPT_TOKEN(anon_sym_get);
      END_STATE();
    case 350:
      ACCEPT_TOKEN(anon_sym_get);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 351:
      ACCEPT_TOKEN(anon_sym_get);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 352:
      ACCEPT_TOKEN(anon_sym_get);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 353:
      ACCEPT_TOKEN(anon_sym_set);
      END_STATE();
    case 354:
      ACCEPT_TOKEN(anon_sym_set);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 355:
      ACCEPT_TOKEN(anon_sym_set);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 356:
      ACCEPT_TOKEN(anon_sym_set);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 357:
      ACCEPT_TOKEN(anon_sym_AMP);
      END_STATE();
    case 358:
      ACCEPT_TOKEN(anon_sym_AMP);
      if (lookahead == '&') ADVANCE(369);
      END_STATE();
    case 359:
      ACCEPT_TOKEN(sym_quest);
      END_STATE();
    case 360:
      ACCEPT_TOKEN(sym_quest);
      if (lookahead == '.') ADVANCE(396);
      if (lookahead == ':') ADVANCE(336);
      END_STATE();
    case 361:
      ACCEPT_TOKEN(anon_sym_STAR);
      END_STATE();
    case 362:
      ACCEPT_TOKEN(anon_sym_STAR);
      if (lookahead == '=') ADVANCE(378);
      END_STATE();
    case 363:
      ACCEPT_TOKEN(anon_sym_DASH_GT);
      END_STATE();
    case 364:
      ACCEPT_TOKEN(sym_label);
      END_STATE();
    case 365:
      ACCEPT_TOKEN(anon_sym_DOT_DOT);
      if (lookahead == '<') ADVANCE(366);
      END_STATE();
    case 366:
      ACCEPT_TOKEN(anon_sym_DOT_DOT_LT);
      END_STATE();
    case 367:
      ACCEPT_TOKEN(anon_sym_BANG);
      END_STATE();
    case 368:
      ACCEPT_TOKEN(anon_sym_BANG);
      if (lookahead == '!') ADVANCE(395);
      if (lookahead == '=') ADVANCE(381);
      END_STATE();
    case 369:
      ACCEPT_TOKEN(anon_sym_AMP_AMP);
      END_STATE();
    case 370:
      ACCEPT_TOKEN(anon_sym_PIPE_PIPE);
      END_STATE();
    case 371:
      ACCEPT_TOKEN(anon_sym_data);
      END_STATE();
    case 372:
      ACCEPT_TOKEN(anon_sym_data);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 373:
      ACCEPT_TOKEN(anon_sym_data);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 374:
      ACCEPT_TOKEN(anon_sym_data);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 375:
      ACCEPT_TOKEN(anon_sym_COLON_COLON);
      END_STATE();
    case 376:
      ACCEPT_TOKEN(anon_sym_PLUS_EQ);
      END_STATE();
    case 377:
      ACCEPT_TOKEN(anon_sym_DASH_EQ);
      END_STATE();
    case 378:
      ACCEPT_TOKEN(anon_sym_STAR_EQ);
      END_STATE();
    case 379:
      ACCEPT_TOKEN(anon_sym_SLASH_EQ);
      END_STATE();
    case 380:
      ACCEPT_TOKEN(anon_sym_PERCENT_EQ);
      END_STATE();
    case 381:
      ACCEPT_TOKEN(anon_sym_BANG_EQ);
      if (lookahead == '=') ADVANCE(382);
      END_STATE();
    case 382:
      ACCEPT_TOKEN(anon_sym_BANG_EQ_EQ);
      END_STATE();
    case 383:
      ACCEPT_TOKEN(anon_sym_EQ_EQ);
      if (lookahead == '=') ADVANCE(384);
      END_STATE();
    case 384:
      ACCEPT_TOKEN(anon_sym_EQ_EQ_EQ);
      END_STATE();
    case 385:
      ACCEPT_TOKEN(anon_sym_LT_EQ);
      END_STATE();
    case 386:
      ACCEPT_TOKEN(anon_sym_GT_EQ);
      END_STATE();
    case 387:
      ACCEPT_TOKEN(anon_sym_PLUS);
      if (lookahead == '+') ADVANCE(393);
      if (lookahead == '=') ADVANCE(376);
      END_STATE();
    case 388:
      ACCEPT_TOKEN(anon_sym_DASH);
      if (lookahead == '-') ADVANCE(394);
      if (lookahead == '=') ADVANCE(377);
      END_STATE();
    case 389:
      ACCEPT_TOKEN(anon_sym_DASH);
      if (lookahead == '-') ADVANCE(394);
      if (lookahead == '=') ADVANCE(377);
      if (lookahead == '>') ADVANCE(363);
      END_STATE();
    case 390:
      ACCEPT_TOKEN(anon_sym_SLASH);
      if (lookahead == '*') ADVANCE(22);
      if (lookahead == '/') ADVANCE(493);
      if (lookahead == '=') ADVANCE(379);
      END_STATE();
    case 391:
      ACCEPT_TOKEN(anon_sym_PERCENT);
      if (lookahead == '=') ADVANCE(380);
      END_STATE();
    case 392:
      ACCEPT_TOKEN(anon_sym_as_QMARK);
      END_STATE();
    case 393:
      ACCEPT_TOKEN(anon_sym_PLUS_PLUS);
      END_STATE();
    case 394:
      ACCEPT_TOKEN(anon_sym_DASH_DASH);
      END_STATE();
    case 395:
      ACCEPT_TOKEN(anon_sym_BANG_BANG);
      END_STATE();
    case 396:
      ACCEPT_TOKEN(anon_sym_QMARK_DOT);
      END_STATE();
    case 397:
      ACCEPT_TOKEN(anon_sym_sealed);
      END_STATE();
    case 398:
      ACCEPT_TOKEN(anon_sym_sealed);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 399:
      ACCEPT_TOKEN(anon_sym_sealed);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 400:
      ACCEPT_TOKEN(anon_sym_sealed);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 401:
      ACCEPT_TOKEN(anon_sym_annotation);
      END_STATE();
    case 402:
      ACCEPT_TOKEN(anon_sym_annotation);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 403:
      ACCEPT_TOKEN(anon_sym_annotation);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 404:
      ACCEPT_TOKEN(anon_sym_annotation);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 405:
      ACCEPT_TOKEN(anon_sym_inner);
      END_STATE();
    case 406:
      ACCEPT_TOKEN(anon_sym_inner);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 407:
      ACCEPT_TOKEN(anon_sym_inner);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 408:
      ACCEPT_TOKEN(anon_sym_inner);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 409:
      ACCEPT_TOKEN(anon_sym_value);
      END_STATE();
    case 410:
      ACCEPT_TOKEN(anon_sym_value);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 411:
      ACCEPT_TOKEN(anon_sym_value);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 412:
      ACCEPT_TOKEN(anon_sym_value);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 413:
      ACCEPT_TOKEN(anon_sym_override);
      END_STATE();
    case 414:
      ACCEPT_TOKEN(anon_sym_override);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 415:
      ACCEPT_TOKEN(anon_sym_override);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 416:
      ACCEPT_TOKEN(anon_sym_override);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 417:
      ACCEPT_TOKEN(anon_sym_lateinit);
      END_STATE();
    case 418:
      ACCEPT_TOKEN(anon_sym_lateinit);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 419:
      ACCEPT_TOKEN(anon_sym_lateinit);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 420:
      ACCEPT_TOKEN(anon_sym_lateinit);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 421:
      ACCEPT_TOKEN(anon_sym_public);
      END_STATE();
    case 422:
      ACCEPT_TOKEN(anon_sym_public);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 423:
      ACCEPT_TOKEN(anon_sym_public);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 424:
      ACCEPT_TOKEN(anon_sym_public);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 425:
      ACCEPT_TOKEN(anon_sym_private);
      END_STATE();
    case 426:
      ACCEPT_TOKEN(anon_sym_private);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 427:
      ACCEPT_TOKEN(anon_sym_private);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 428:
      ACCEPT_TOKEN(anon_sym_private);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 429:
      ACCEPT_TOKEN(anon_sym_internal);
      END_STATE();
    case 430:
      ACCEPT_TOKEN(anon_sym_internal);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 431:
      ACCEPT_TOKEN(anon_sym_internal);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 432:
      ACCEPT_TOKEN(anon_sym_internal);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 433:
      ACCEPT_TOKEN(anon_sym_protected);
      END_STATE();
    case 434:
      ACCEPT_TOKEN(anon_sym_protected);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 435:
      ACCEPT_TOKEN(anon_sym_protected);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 436:
      ACCEPT_TOKEN(anon_sym_protected);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 437:
      ACCEPT_TOKEN(anon_sym_tailrec);
      END_STATE();
    case 438:
      ACCEPT_TOKEN(anon_sym_tailrec);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 439:
      ACCEPT_TOKEN(anon_sym_tailrec);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 440:
      ACCEPT_TOKEN(anon_sym_tailrec);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 441:
      ACCEPT_TOKEN(anon_sym_operator);
      END_STATE();
    case 442:
      ACCEPT_TOKEN(anon_sym_operator);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 443:
      ACCEPT_TOKEN(anon_sym_operator);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 444:
      ACCEPT_TOKEN(anon_sym_operator);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 445:
      ACCEPT_TOKEN(anon_sym_infix);
      END_STATE();
    case 446:
      ACCEPT_TOKEN(anon_sym_infix);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 447:
      ACCEPT_TOKEN(anon_sym_infix);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 448:
      ACCEPT_TOKEN(anon_sym_infix);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 449:
      ACCEPT_TOKEN(anon_sym_inline);
      END_STATE();
    case 450:
      ACCEPT_TOKEN(anon_sym_inline);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 451:
      ACCEPT_TOKEN(anon_sym_inline);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 452:
      ACCEPT_TOKEN(anon_sym_inline);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 453:
      ACCEPT_TOKEN(anon_sym_external);
      END_STATE();
    case 454:
      ACCEPT_TOKEN(anon_sym_external);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 455:
      ACCEPT_TOKEN(anon_sym_external);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 456:
      ACCEPT_TOKEN(anon_sym_external);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 457:
      ACCEPT_TOKEN(anon_sym_const);
      END_STATE();
    case 458:
      ACCEPT_TOKEN(anon_sym_const);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 459:
      ACCEPT_TOKEN(anon_sym_const);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 460:
      ACCEPT_TOKEN(anon_sym_const);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 461:
      ACCEPT_TOKEN(anon_sym_abstract);
      END_STATE();
    case 462:
      ACCEPT_TOKEN(anon_sym_abstract);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 463:
      ACCEPT_TOKEN(anon_sym_abstract);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 464:
      ACCEPT_TOKEN(anon_sym_abstract);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 465:
      ACCEPT_TOKEN(anon_sym_final);
      END_STATE();
    case 466:
      ACCEPT_TOKEN(anon_sym_final);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 467:
      ACCEPT_TOKEN(anon_sym_final);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 468:
      ACCEPT_TOKEN(anon_sym_final);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 469:
      ACCEPT_TOKEN(anon_sym_open);
      END_STATE();
    case 470:
      ACCEPT_TOKEN(anon_sym_open);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 471:
      ACCEPT_TOKEN(anon_sym_open);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 472:
      ACCEPT_TOKEN(anon_sym_open);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 473:
      ACCEPT_TOKEN(anon_sym_vararg);
      END_STATE();
    case 474:
      ACCEPT_TOKEN(anon_sym_vararg);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 475:
      ACCEPT_TOKEN(anon_sym_vararg);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 476:
      ACCEPT_TOKEN(anon_sym_vararg);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 477:
      ACCEPT_TOKEN(anon_sym_noinline);
      END_STATE();
    case 478:
      ACCEPT_TOKEN(anon_sym_noinline);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 479:
      ACCEPT_TOKEN(anon_sym_noinline);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 480:
      ACCEPT_TOKEN(anon_sym_noinline);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 481:
      ACCEPT_TOKEN(anon_sym_crossinline);
      END_STATE();
    case 482:
      ACCEPT_TOKEN(anon_sym_crossinline);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 483:
      ACCEPT_TOKEN(anon_sym_crossinline);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 484:
      ACCEPT_TOKEN(anon_sym_crossinline);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 485:
      ACCEPT_TOKEN(anon_sym_expect);
      END_STATE();
    case 486:
      ACCEPT_TOKEN(anon_sym_expect);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 487:
      ACCEPT_TOKEN(anon_sym_expect);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 488:
      ACCEPT_TOKEN(anon_sym_expect);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 489:
      ACCEPT_TOKEN(anon_sym_actual);
      END_STATE();
    case 490:
      ACCEPT_TOKEN(anon_sym_actual);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 491:
      ACCEPT_TOKEN(anon_sym_actual);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(167);
      END_STATE();
    case 492:
      ACCEPT_TOKEN(anon_sym_actual);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 493:
      ACCEPT_TOKEN(sym_line_comment);
      if (lookahead != 0 &&
          lookahead != '\n' &&
          lookahead != '\r') ADVANCE(493);
      END_STATE();
    case 494:
      ACCEPT_TOKEN(sym_multiline_comment);
      END_STATE();
    case 495:
      ACCEPT_TOKEN(anon_sym_return_AT);
      END_STATE();
    case 496:
      ACCEPT_TOKEN(anon_sym_continue_AT);
      END_STATE();
    case 497:
      ACCEPT_TOKEN(anon_sym_break_AT);
      END_STATE();
    case 498:
      ACCEPT_TOKEN(anon_sym_this_AT);
      END_STATE();
    case 499:
      ACCEPT_TOKEN(anon_sym_super_AT);
      END_STATE();
    case 500:
      ACCEPT_TOKEN(anon_sym_AT2);
      END_STATE();
    case 501:
      ACCEPT_TOKEN(sym_real_literal);
      END_STATE();
    case 502:
      ACCEPT_TOKEN(sym_real_literal);
      if (lookahead == '+' ||
          lookahead == '-') ADVANCE(504);
      if (lookahead == 'F' ||
          lookahead == 'f') ADVANCE(501);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(504);
      END_STATE();
    case 503:
      ACCEPT_TOKEN(sym_real_literal);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(502);
      if (lookahead == 'F' ||
          lookahead == 'f') ADVANCE(501);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(503);
      END_STATE();
    case 504:
      ACCEPT_TOKEN(sym_real_literal);
      if (lookahead == 'F' ||
          lookahead == 'f') ADVANCE(501);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(504);
      END_STATE();
    case 505:
      ACCEPT_TOKEN(sym_integer_literal);
      ADVANCE_MAP(
        '.', 304,
        'B', 508,
        'b', 508,
        'E', 502,
        'e', 502,
        'F', 501,
        'f', 501,
        'X', 507,
        'x', 507,
      );
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(506);
      END_STATE();
    case 506:
      ACCEPT_TOKEN(sym_integer_literal);
      if (lookahead == '.') ADVANCE(304);
      if (lookahead == 'E' ||
          lookahead == 'e') ADVANCE(502);
      if (lookahead == 'F' ||
          lookahead == 'f') ADVANCE(501);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(506);
      END_STATE();
    case 507:
      ACCEPT_TOKEN(sym_hex_literal);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'F') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'f')) ADVANCE(507);
      END_STATE();
    case 508:
      ACCEPT_TOKEN(sym_bin_literal);
      if (('0' <= lookahead && lookahead <= '9') ||
          lookahead == '_') ADVANCE(508);
      END_STATE();
    case 509:
      ACCEPT_TOKEN(anon_sym_SQUOTE);
      END_STATE();
    case 510:
      ACCEPT_TOKEN(aux_sym_character_literal_token1);
      END_STATE();
    case 511:
      ACCEPT_TOKEN(aux_sym_character_literal_token1);
      if (lookahead == '*') ADVANCE(22);
      if (lookahead == '/') ADVANCE(493);
      END_STATE();
    case 512:
      ACCEPT_TOKEN(aux_sym_character_literal_token1);
      if (lookahead == '/') ADVANCE(511);
      if (lookahead == '\t' ||
          lookahead == 0x0b ||
          lookahead == '\f' ||
          lookahead == ' ') ADVANCE(512);
      if (lookahead != 0 &&
          (lookahead < '\t' || '\r' < lookahead) &&
          lookahead != '\'' &&
          lookahead != '\\') ADVANCE(510);
      END_STATE();
    case 513:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '?') ADVANCE(392);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 514:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(592);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 515:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(587);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 516:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(372);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 517:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(577);
      if (lookahead == 'h') ADVANCE(576);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 518:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(577);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 519:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(656);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 520:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(594);
      if (lookahead == 't') ADVANCE(354);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 521:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(659);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 522:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(588);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 523:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(589);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 524:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(590);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 525:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(629);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 526:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(591);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 527:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(657);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 528:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(658);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 529:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(537);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 530:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'a') ADVANCE(660);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('b' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 531:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'b') ADVANCE(643);
      if (lookahead == 'c') ADVANCE(647);
      if (lookahead == 'n') ADVANCE(603);
      if (lookahead == 's') ADVANCE(513);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 532:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'b') ADVANCE(643);
      if (lookahead == 'c') ADVANCE(647);
      if (lookahead == 'n') ADVANCE(603);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 533:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'b') ADVANCE(593);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 534:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(422);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 535:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(438);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 536:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(650);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 537:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(652);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 538:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'c') ADVANCE(661);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 539:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(398);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 540:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(333);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 541:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(434);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 542:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'd') ADVANCE(552);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 543:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(520);
      if (lookahead == 'u') ADVANCE(625);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 544:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(520);
      if (lookahead == 'u') ADVANCE(640);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 545:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(600);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 546:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(536);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 547:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(539);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 548:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(410);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 549:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(450);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 550:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(426);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 551:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(478);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 552:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(414);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 553:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(482);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 554:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(633);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 555:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(515);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 556:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(671);
      if (lookahead == 'i') ADVANCE(614);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 557:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(671);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 558:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(648);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 559:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(535);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 560:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(638);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 561:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(541);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 562:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(628);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 563:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(677);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 564:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(632);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 565:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(604);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 566:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(654);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 567:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(538);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 568:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(582);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 569:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'e') ADVANCE(639);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 570:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'f') ADVANCE(573);
      if (lookahead == 'l') ADVANCE(581);
      if (lookahead == 'n') ADVANCE(562);
      if (lookahead == 't') ADVANCE(569);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 571:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'g') ADVANCE(474);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 572:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(668);
      if (lookahead == 'o') ADVANCE(662);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 573:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(670);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 574:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(534);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 575:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(542);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 576:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(641);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 577:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(595);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 578:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(605);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 579:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(607);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 580:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(620);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 581:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(611);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 582:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(608);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 583:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(653);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 584:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(612);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 585:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(613);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 586:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'i') ADVANCE(615);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 587:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'k') ADVANCE(674);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 588:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(466);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 589:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(490);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 590:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(454);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 591:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(430);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 592:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(665);
      if (lookahead == 'r') ADVANCE(525);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 593:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(574);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 594:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(547);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 595:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(637);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 596:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(584);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 597:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'l') ADVANCE(585);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 598:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(570);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 599:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(644);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 600:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(470);
      if (lookahead == 'r') ADVANCE(527);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 601:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(402);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 602:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(645);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 603:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(618);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 604:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(540);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 605:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(522);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 606:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(676);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 607:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(596);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 608:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(583);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 609:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(524);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 610:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(526);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 611:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(549);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 612:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(551);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 613:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(553);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 614:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(666);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 615:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'n') ADVANCE(597);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 616:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(642);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 617:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(599);
      if (lookahead == 'r') ADVANCE(616);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 618:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(663);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 619:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(630);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 620:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(601);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 621:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(602);
      if (lookahead == 'r') ADVANCE(616);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 622:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'o') ADVANCE(579);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 623:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(545);
      if (lookahead == 'v') ADVANCE(554);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 624:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(546);
      if (lookahead == 't') ADVANCE(560);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 625:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(564);
      if (lookahead == 's') ADVANCE(626);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 626:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'p') ADVANCE(565);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 627:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(572);
      if (lookahead == 'u') ADVANCE(533);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 628:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(406);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 629:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(571);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 630:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(442);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 631:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(555);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 632:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(675);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 633:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(634);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 634:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(575);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 635:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(529);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 636:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(606);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 637:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(559);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 638:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(609);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 639:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'r') ADVANCE(610);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 640:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(626);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 641:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(673);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 642:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(646);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 643:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(655);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 644:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(649);
      if (lookahead == 't') ADVANCE(556);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 645:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(649);
      if (lookahead == 't') ADVANCE(557);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 646:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 's') ADVANCE(586);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 647:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(664);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 648:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(350);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 649:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(458);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 650:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(486);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 651:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(342);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 652:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(462);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 653:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(418);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 654:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(667);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 655:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(635);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 656:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(516);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 657:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(619);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 658:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(580);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 659:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(568);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 660:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(550);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 661:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(561);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 662:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(567);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 663:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 't') ADVANCE(528);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 664:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'u') ADVANCE(523);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 665:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'u') ADVANCE(548);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 666:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'u') ADVANCE(563);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 667:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'u') ADVANCE(636);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 668:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'v') ADVANCE(530);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 669:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'x') ADVANCE(624);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 670:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'x') ADVANCE(446);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 671:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (lookahead == 'x') ADVANCE(651);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 672:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(364);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 673:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(498);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 674:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(497);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 675:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(499);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 676:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(495);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 677:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == '@') ADVANCE(496);
      if (('0' <= lookahead && lookahead <= '9') ||
          ('A' <= lookahead && lookahead <= 'Z') ||
          lookahead == '_' ||
          ('a' <= lookahead && lookahead <= 'z')) ADVANCE(672);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 678:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(748);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 679:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(374);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 680:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(734);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 681:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(805);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 682:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(751);
      if (lookahead == 't') ADVANCE(356);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 683:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(751);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 684:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(808);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 685:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(744);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 686:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(745);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 687:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(782);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 688:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(746);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 689:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(747);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 690:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(806);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 691:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(807);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 692:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(809);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 693:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'a') ADVANCE(699);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 694:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'b') ADVANCE(792);
      if (lookahead == 'c') ADVANCE(796);
      if (lookahead == 'n') ADVANCE(758);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 695:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'b') ADVANCE(749);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 696:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'c') ADVANCE(424);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 697:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'c') ADVANCE(440);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 698:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'c') ADVANCE(800);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 699:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'c') ADVANCE(802);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 700:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'c') ADVANCE(810);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 701:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'd') ADVANCE(400);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 702:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'd') ADVANCE(335);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 703:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'd') ADVANCE(436);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 704:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'd') ADVANCE(714);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 705:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(682);
      if (lookahead == 'u') ADVANCE(790);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 706:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(756);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 707:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(785);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 708:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(698);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 709:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(701);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 710:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(412);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 711:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(452);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 712:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(428);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 713:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(480);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 714:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(416);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 715:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(484);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 716:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(819);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 717:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(797);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 718:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(788);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 719:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(697);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 720:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(781);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 721:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(703);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 722:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(759);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 723:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(683);
      if (lookahead == 'u') ADVANCE(790);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 724:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(798);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 725:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(700);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 726:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(739);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 727:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'e') ADVANCE(789);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 728:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'f') ADVANCE(731);
      if (lookahead == 'l') ADVANCE(738);
      if (lookahead == 'n') ADVANCE(720);
      if (lookahead == 't') ADVANCE(727);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 729:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'g') ADVANCE(476);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 730:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(816);
      if (lookahead == 'o') ADVANCE(811);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 731:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(818);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 732:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(696);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 733:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(704);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 734:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(750);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 735:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(760);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 736:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(761);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 737:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(774);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 738:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(765);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 739:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(762);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 740:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(803);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 741:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(766);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 742:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(767);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 743:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'i') ADVANCE(769);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 744:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(468);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 745:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(492);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 746:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(456);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 747:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(432);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 748:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(815);
      if (lookahead == 'r') ADVANCE(687);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 749:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(732);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 750:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(787);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 751:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(709);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 752:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(741);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 753:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'l') ADVANCE(742);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 754:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(728);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 755:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(793);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 756:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(472);
      if (lookahead == 'r') ADVANCE(690);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 757:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(404);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 758:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(772);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 759:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(702);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 760:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(685);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 761:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(752);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 762:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(740);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 763:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(688);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 764:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(689);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 765:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(711);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 766:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(713);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 767:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(715);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 768:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(794);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 769:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'n') ADVANCE(753);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 770:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(755);
      if (lookahead == 'r') ADVANCE(771);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 771:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(791);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 772:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(812);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 773:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(783);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 774:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(757);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 775:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(768);
      if (lookahead == 'r') ADVANCE(771);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 776:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'o') ADVANCE(736);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 777:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'p') ADVANCE(706);
      if (lookahead == 'v') ADVANCE(707);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 778:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'p') ADVANCE(708);
      if (lookahead == 't') ADVANCE(718);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 779:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'p') ADVANCE(722);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 780:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(730);
      if (lookahead == 'u') ADVANCE(695);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 781:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(408);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 782:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(729);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 783:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(444);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 784:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(733);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 785:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(784);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 786:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(693);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 787:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(719);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 788:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(763);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 789:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'r') ADVANCE(764);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 790:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 's') ADVANCE(779);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 791:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 's') ADVANCE(795);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 792:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 's') ADVANCE(804);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 793:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 's') ADVANCE(799);
      if (lookahead == 't') ADVANCE(716);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 794:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 's') ADVANCE(799);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 795:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 's') ADVANCE(743);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 796:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(814);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 797:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(352);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 798:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(356);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 799:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(460);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 800:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(488);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 801:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(344);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 802:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(464);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 803:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(420);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 804:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(786);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 805:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(679);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 806:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(773);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 807:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(737);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 808:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(726);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 809:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(712);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 810:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(721);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 811:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(725);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 812:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 't') ADVANCE(691);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 813:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'u') ADVANCE(790);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 814:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'u') ADVANCE(686);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 815:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'u') ADVANCE(710);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 816:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'v') ADVANCE(692);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 817:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'x') ADVANCE(778);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 818:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'x') ADVANCE(448);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 819:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (lookahead == 'x') ADVANCE(801);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 820:
      ACCEPT_TOKEN(sym__alpha_identifier);
      if (set_contains(sym__alpha_identifier_character_set_2, 657, lookahead)) ADVANCE(820);
      END_STATE();
    case 821:
      ACCEPT_TOKEN(anon_sym_BSLASHu);
      END_STATE();
    case 822:
      ACCEPT_TOKEN(aux_sym__uni_character_literal_token1);
      END_STATE();
    case 823:
      ACCEPT_TOKEN(sym__escaped_identifier);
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
        'b', 2,
        'c', 3,
        'd', 4,
        'e', 5,
        'f', 6,
        'i', 7,
        'n', 8,
        'o', 9,
        'p', 10,
        'r', 11,
        's', 12,
        't', 13,
        'v', 14,
        'w', 15,
        'L', 16,
        'l', 16,
        'U', 17,
        'u', 17,
      );
      if (('\t' <= lookahead && lookahead <= '\r') ||
          lookahead == ' ') SKIP(0);
      END_STATE();
    case 1:
      if (lookahead == 'l') ADVANCE(18);
      if (lookahead == 's') ADVANCE(19);
      END_STATE();
    case 2:
      if (lookahead == 'r') ADVANCE(20);
      if (lookahead == 'y') ADVANCE(21);
      END_STATE();
    case 3:
      if (lookahead == 'a') ADVANCE(22);
      if (lookahead == 'l') ADVANCE(23);
      if (lookahead == 'o') ADVANCE(24);
      END_STATE();
    case 4:
      if (lookahead == 'e') ADVANCE(25);
      if (lookahead == 'o') ADVANCE(26);
      if (lookahead == 'y') ADVANCE(27);
      END_STATE();
    case 5:
      if (lookahead == 'l') ADVANCE(28);
      if (lookahead == 'n') ADVANCE(29);
      END_STATE();
    case 6:
      if (lookahead == 'a') ADVANCE(30);
      if (lookahead == 'i') ADVANCE(31);
      if (lookahead == 'o') ADVANCE(32);
      if (lookahead == 'u') ADVANCE(33);
      END_STATE();
    case 7:
      if (lookahead == 'f') ADVANCE(34);
      if (lookahead == 'm') ADVANCE(35);
      if (lookahead == 'n') ADVANCE(36);
      if (lookahead == 's') ADVANCE(37);
      END_STATE();
    case 8:
      if (lookahead == 'u') ADVANCE(38);
      END_STATE();
    case 9:
      if (lookahead == 'b') ADVANCE(39);
      if (lookahead == 'u') ADVANCE(40);
      END_STATE();
    case 10:
      if (lookahead == 'a') ADVANCE(41);
      if (lookahead == 'r') ADVANCE(42);
      END_STATE();
    case 11:
      if (lookahead == 'e') ADVANCE(43);
      END_STATE();
    case 12:
      if (lookahead == 'e') ADVANCE(44);
      if (lookahead == 'u') ADVANCE(45);
      END_STATE();
    case 13:
      if (lookahead == 'h') ADVANCE(46);
      if (lookahead == 'r') ADVANCE(47);
      if (lookahead == 'y') ADVANCE(48);
      END_STATE();
    case 14:
      if (lookahead == 'a') ADVANCE(49);
      END_STATE();
    case 15:
      if (lookahead == 'h') ADVANCE(50);
      END_STATE();
    case 16:
      ACCEPT_TOKEN(aux_sym_long_literal_token1);
      END_STATE();
    case 17:
      ACCEPT_TOKEN(aux_sym_unsigned_literal_token1);
      if (lookahead == 'L') ADVANCE(51);
      END_STATE();
    case 18:
      if (lookahead == 'l') ADVANCE(52);
      END_STATE();
    case 19:
      ACCEPT_TOKEN(anon_sym_as);
      END_STATE();
    case 20:
      if (lookahead == 'e') ADVANCE(53);
      END_STATE();
    case 21:
      ACCEPT_TOKEN(anon_sym_by);
      END_STATE();
    case 22:
      if (lookahead == 't') ADVANCE(54);
      END_STATE();
    case 23:
      if (lookahead == 'a') ADVANCE(55);
      END_STATE();
    case 24:
      if (lookahead == 'm') ADVANCE(56);
      if (lookahead == 'n') ADVANCE(57);
      END_STATE();
    case 25:
      if (lookahead == 'l') ADVANCE(58);
      END_STATE();
    case 26:
      ACCEPT_TOKEN(anon_sym_do);
      END_STATE();
    case 27:
      if (lookahead == 'n') ADVANCE(59);
      END_STATE();
    case 28:
      if (lookahead == 's') ADVANCE(60);
      END_STATE();
    case 29:
      if (lookahead == 'u') ADVANCE(61);
      END_STATE();
    case 30:
      if (lookahead == 'l') ADVANCE(62);
      END_STATE();
    case 31:
      if (lookahead == 'e') ADVANCE(63);
      if (lookahead == 'l') ADVANCE(64);
      if (lookahead == 'n') ADVANCE(65);
      END_STATE();
    case 32:
      if (lookahead == 'r') ADVANCE(66);
      END_STATE();
    case 33:
      if (lookahead == 'n') ADVANCE(67);
      END_STATE();
    case 34:
      ACCEPT_TOKEN(anon_sym_if);
      END_STATE();
    case 35:
      if (lookahead == 'p') ADVANCE(68);
      END_STATE();
    case 36:
      ACCEPT_TOKEN(anon_sym_in);
      if (lookahead == 'i') ADVANCE(69);
      if (lookahead == 't') ADVANCE(70);
      END_STATE();
    case 37:
      ACCEPT_TOKEN(anon_sym_is);
      END_STATE();
    case 38:
      if (lookahead == 'l') ADVANCE(71);
      END_STATE();
    case 39:
      if (lookahead == 'j') ADVANCE(72);
      END_STATE();
    case 40:
      if (lookahead == 't') ADVANCE(73);
      END_STATE();
    case 41:
      if (lookahead == 'c') ADVANCE(74);
      if (lookahead == 'r') ADVANCE(75);
      END_STATE();
    case 42:
      if (lookahead == 'o') ADVANCE(76);
      END_STATE();
    case 43:
      if (lookahead == 'c') ADVANCE(77);
      if (lookahead == 'i') ADVANCE(78);
      if (lookahead == 't') ADVANCE(79);
      END_STATE();
    case 44:
      if (lookahead == 't') ADVANCE(80);
      END_STATE();
    case 45:
      if (lookahead == 'p') ADVANCE(81);
      END_STATE();
    case 46:
      if (lookahead == 'i') ADVANCE(82);
      if (lookahead == 'r') ADVANCE(83);
      END_STATE();
    case 47:
      if (lookahead == 'u') ADVANCE(84);
      if (lookahead == 'y') ADVANCE(85);
      END_STATE();
    case 48:
      if (lookahead == 'p') ADVANCE(86);
      END_STATE();
    case 49:
      if (lookahead == 'l') ADVANCE(87);
      if (lookahead == 'r') ADVANCE(88);
      END_STATE();
    case 50:
      if (lookahead == 'e') ADVANCE(89);
      if (lookahead == 'i') ADVANCE(90);
      END_STATE();
    case 51:
      ACCEPT_TOKEN(aux_sym_unsigned_literal_token1);
      END_STATE();
    case 52:
      ACCEPT_TOKEN(anon_sym_all);
      END_STATE();
    case 53:
      if (lookahead == 'a') ADVANCE(91);
      END_STATE();
    case 54:
      if (lookahead == 'c') ADVANCE(92);
      END_STATE();
    case 55:
      if (lookahead == 's') ADVANCE(93);
      END_STATE();
    case 56:
      if (lookahead == 'p') ADVANCE(94);
      END_STATE();
    case 57:
      if (lookahead == 's') ADVANCE(95);
      if (lookahead == 't') ADVANCE(96);
      END_STATE();
    case 58:
      if (lookahead == 'e') ADVANCE(97);
      END_STATE();
    case 59:
      if (lookahead == 'a') ADVANCE(98);
      END_STATE();
    case 60:
      if (lookahead == 'e') ADVANCE(99);
      END_STATE();
    case 61:
      if (lookahead == 'm') ADVANCE(100);
      END_STATE();
    case 62:
      if (lookahead == 's') ADVANCE(101);
      END_STATE();
    case 63:
      if (lookahead == 'l') ADVANCE(102);
      END_STATE();
    case 64:
      if (lookahead == 'e') ADVANCE(103);
      END_STATE();
    case 65:
      if (lookahead == 'a') ADVANCE(104);
      END_STATE();
    case 66:
      ACCEPT_TOKEN(anon_sym_for);
      END_STATE();
    case 67:
      ACCEPT_TOKEN(anon_sym_fun);
      END_STATE();
    case 68:
      if (lookahead == 'o') ADVANCE(105);
      END_STATE();
    case 69:
      if (lookahead == 't') ADVANCE(106);
      END_STATE();
    case 70:
      if (lookahead == 'e') ADVANCE(107);
      END_STATE();
    case 71:
      if (lookahead == 'l') ADVANCE(108);
      END_STATE();
    case 72:
      if (lookahead == 'e') ADVANCE(109);
      END_STATE();
    case 73:
      ACCEPT_TOKEN(anon_sym_out);
      END_STATE();
    case 74:
      if (lookahead == 'k') ADVANCE(110);
      END_STATE();
    case 75:
      if (lookahead == 'a') ADVANCE(111);
      END_STATE();
    case 76:
      if (lookahead == 'p') ADVANCE(112);
      END_STATE();
    case 77:
      if (lookahead == 'e') ADVANCE(113);
      END_STATE();
    case 78:
      if (lookahead == 'f') ADVANCE(114);
      END_STATE();
    case 79:
      if (lookahead == 'u') ADVANCE(115);
      END_STATE();
    case 80:
      if (lookahead == 'p') ADVANCE(116);
      END_STATE();
    case 81:
      if (lookahead == 'e') ADVANCE(117);
      END_STATE();
    case 82:
      if (lookahead == 's') ADVANCE(118);
      END_STATE();
    case 83:
      if (lookahead == 'o') ADVANCE(119);
      END_STATE();
    case 84:
      if (lookahead == 'e') ADVANCE(120);
      END_STATE();
    case 85:
      ACCEPT_TOKEN(anon_sym_try);
      END_STATE();
    case 86:
      if (lookahead == 'e') ADVANCE(121);
      END_STATE();
    case 87:
      ACCEPT_TOKEN(anon_sym_val);
      END_STATE();
    case 88:
      ACCEPT_TOKEN(anon_sym_var);
      END_STATE();
    case 89:
      if (lookahead == 'n') ADVANCE(122);
      if (lookahead == 'r') ADVANCE(123);
      END_STATE();
    case 90:
      if (lookahead == 'l') ADVANCE(124);
      END_STATE();
    case 91:
      if (lookahead == 'k') ADVANCE(125);
      END_STATE();
    case 92:
      if (lookahead == 'h') ADVANCE(126);
      END_STATE();
    case 93:
      if (lookahead == 's') ADVANCE(127);
      END_STATE();
    case 94:
      if (lookahead == 'a') ADVANCE(128);
      END_STATE();
    case 95:
      if (lookahead == 't') ADVANCE(129);
      END_STATE();
    case 96:
      if (lookahead == 'i') ADVANCE(130);
      END_STATE();
    case 97:
      if (lookahead == 'g') ADVANCE(131);
      END_STATE();
    case 98:
      if (lookahead == 'm') ADVANCE(132);
      END_STATE();
    case 99:
      ACCEPT_TOKEN(anon_sym_else);
      END_STATE();
    case 100:
      ACCEPT_TOKEN(anon_sym_enum);
      END_STATE();
    case 101:
      if (lookahead == 'e') ADVANCE(133);
      END_STATE();
    case 102:
      if (lookahead == 'd') ADVANCE(134);
      END_STATE();
    case 103:
      ACCEPT_TOKEN(anon_sym_file);
      END_STATE();
    case 104:
      if (lookahead == 'l') ADVANCE(135);
      END_STATE();
    case 105:
      if (lookahead == 'r') ADVANCE(136);
      END_STATE();
    case 106:
      ACCEPT_TOKEN(anon_sym_init);
      END_STATE();
    case 107:
      if (lookahead == 'r') ADVANCE(137);
      END_STATE();
    case 108:
      ACCEPT_TOKEN(sym_null_literal);
      END_STATE();
    case 109:
      if (lookahead == 'c') ADVANCE(138);
      END_STATE();
    case 110:
      if (lookahead == 'a') ADVANCE(139);
      END_STATE();
    case 111:
      if (lookahead == 'm') ADVANCE(140);
      END_STATE();
    case 112:
      if (lookahead == 'e') ADVANCE(141);
      END_STATE();
    case 113:
      if (lookahead == 'i') ADVANCE(142);
      END_STATE();
    case 114:
      if (lookahead == 'i') ADVANCE(143);
      END_STATE();
    case 115:
      if (lookahead == 'r') ADVANCE(144);
      END_STATE();
    case 116:
      if (lookahead == 'a') ADVANCE(145);
      END_STATE();
    case 117:
      if (lookahead == 'r') ADVANCE(146);
      END_STATE();
    case 118:
      ACCEPT_TOKEN(anon_sym_this);
      END_STATE();
    case 119:
      if (lookahead == 'w') ADVANCE(147);
      END_STATE();
    case 120:
      ACCEPT_TOKEN(anon_sym_true);
      END_STATE();
    case 121:
      if (lookahead == 'a') ADVANCE(148);
      END_STATE();
    case 122:
      ACCEPT_TOKEN(anon_sym_when);
      END_STATE();
    case 123:
      if (lookahead == 'e') ADVANCE(149);
      END_STATE();
    case 124:
      if (lookahead == 'e') ADVANCE(150);
      END_STATE();
    case 125:
      ACCEPT_TOKEN(anon_sym_break);
      END_STATE();
    case 126:
      ACCEPT_TOKEN(anon_sym_catch);
      END_STATE();
    case 127:
      ACCEPT_TOKEN(anon_sym_class);
      END_STATE();
    case 128:
      if (lookahead == 'n') ADVANCE(151);
      END_STATE();
    case 129:
      if (lookahead == 'r') ADVANCE(152);
      END_STATE();
    case 130:
      if (lookahead == 'n') ADVANCE(153);
      END_STATE();
    case 131:
      if (lookahead == 'a') ADVANCE(154);
      END_STATE();
    case 132:
      if (lookahead == 'i') ADVANCE(155);
      END_STATE();
    case 133:
      ACCEPT_TOKEN(anon_sym_false);
      END_STATE();
    case 134:
      ACCEPT_TOKEN(anon_sym_field);
      END_STATE();
    case 135:
      if (lookahead == 'l') ADVANCE(156);
      END_STATE();
    case 136:
      if (lookahead == 't') ADVANCE(157);
      END_STATE();
    case 137:
      if (lookahead == 'f') ADVANCE(158);
      END_STATE();
    case 138:
      if (lookahead == 't') ADVANCE(159);
      END_STATE();
    case 139:
      if (lookahead == 'g') ADVANCE(160);
      END_STATE();
    case 140:
      ACCEPT_TOKEN(anon_sym_param);
      END_STATE();
    case 141:
      if (lookahead == 'r') ADVANCE(161);
      END_STATE();
    case 142:
      if (lookahead == 'v') ADVANCE(162);
      END_STATE();
    case 143:
      if (lookahead == 'e') ADVANCE(163);
      END_STATE();
    case 144:
      if (lookahead == 'n') ADVANCE(164);
      END_STATE();
    case 145:
      if (lookahead == 'r') ADVANCE(165);
      END_STATE();
    case 146:
      ACCEPT_TOKEN(anon_sym_super);
      END_STATE();
    case 147:
      ACCEPT_TOKEN(anon_sym_throw);
      END_STATE();
    case 148:
      if (lookahead == 'l') ADVANCE(166);
      END_STATE();
    case 149:
      ACCEPT_TOKEN(anon_sym_where);
      END_STATE();
    case 150:
      ACCEPT_TOKEN(anon_sym_while);
      END_STATE();
    case 151:
      if (lookahead == 'i') ADVANCE(167);
      END_STATE();
    case 152:
      if (lookahead == 'u') ADVANCE(168);
      END_STATE();
    case 153:
      if (lookahead == 'u') ADVANCE(169);
      END_STATE();
    case 154:
      if (lookahead == 't') ADVANCE(170);
      END_STATE();
    case 155:
      if (lookahead == 'c') ADVANCE(171);
      END_STATE();
    case 156:
      if (lookahead == 'y') ADVANCE(172);
      END_STATE();
    case 157:
      ACCEPT_TOKEN(anon_sym_import);
      END_STATE();
    case 158:
      if (lookahead == 'a') ADVANCE(173);
      END_STATE();
    case 159:
      ACCEPT_TOKEN(anon_sym_object);
      END_STATE();
    case 160:
      if (lookahead == 'e') ADVANCE(174);
      END_STATE();
    case 161:
      if (lookahead == 't') ADVANCE(175);
      END_STATE();
    case 162:
      if (lookahead == 'e') ADVANCE(176);
      END_STATE();
    case 163:
      if (lookahead == 'd') ADVANCE(177);
      END_STATE();
    case 164:
      ACCEPT_TOKEN(anon_sym_return);
      END_STATE();
    case 165:
      if (lookahead == 'a') ADVANCE(178);
      END_STATE();
    case 166:
      if (lookahead == 'i') ADVANCE(179);
      END_STATE();
    case 167:
      if (lookahead == 'o') ADVANCE(180);
      END_STATE();
    case 168:
      if (lookahead == 'c') ADVANCE(181);
      END_STATE();
    case 169:
      if (lookahead == 'e') ADVANCE(182);
      END_STATE();
    case 170:
      if (lookahead == 'e') ADVANCE(183);
      END_STATE();
    case 171:
      ACCEPT_TOKEN(anon_sym_dynamic);
      END_STATE();
    case 172:
      ACCEPT_TOKEN(anon_sym_finally);
      END_STATE();
    case 173:
      if (lookahead == 'c') ADVANCE(184);
      END_STATE();
    case 174:
      ACCEPT_TOKEN(anon_sym_package);
      END_STATE();
    case 175:
      if (lookahead == 'y') ADVANCE(185);
      END_STATE();
    case 176:
      if (lookahead == 'r') ADVANCE(186);
      END_STATE();
    case 177:
      ACCEPT_TOKEN(anon_sym_reified);
      END_STATE();
    case 178:
      if (lookahead == 'm') ADVANCE(187);
      END_STATE();
    case 179:
      if (lookahead == 'a') ADVANCE(188);
      END_STATE();
    case 180:
      if (lookahead == 'n') ADVANCE(189);
      END_STATE();
    case 181:
      if (lookahead == 't') ADVANCE(190);
      END_STATE();
    case 182:
      ACCEPT_TOKEN(anon_sym_continue);
      END_STATE();
    case 183:
      ACCEPT_TOKEN(anon_sym_delegate);
      END_STATE();
    case 184:
      if (lookahead == 'e') ADVANCE(191);
      END_STATE();
    case 185:
      ACCEPT_TOKEN(anon_sym_property);
      END_STATE();
    case 186:
      ACCEPT_TOKEN(anon_sym_receiver);
      END_STATE();
    case 187:
      ACCEPT_TOKEN(anon_sym_setparam);
      END_STATE();
    case 188:
      if (lookahead == 's') ADVANCE(192);
      END_STATE();
    case 189:
      ACCEPT_TOKEN(anon_sym_companion);
      END_STATE();
    case 190:
      if (lookahead == 'o') ADVANCE(193);
      END_STATE();
    case 191:
      ACCEPT_TOKEN(anon_sym_interface);
      END_STATE();
    case 192:
      ACCEPT_TOKEN(anon_sym_typealias);
      END_STATE();
    case 193:
      if (lookahead == 'r') ADVANCE(194);
      END_STATE();
    case 194:
      ACCEPT_TOKEN(anon_sym_constructor);
      END_STATE();
    default:
      return false;
  }
}

static TSLexMode ts_lex_modes[STATE_COUNT];
_Static_assert(sizeof(ts_lex_modes) == 45788, "ts_lex_modes");

static uint16_t ts_parse_table[LARGE_STATE_COUNT][SYMBOL_COUNT];
_Static_assert(sizeof(ts_parse_table) == 5397886, "ts_parse_table");

static uint16_t ts_small_parse_table[309562 / sizeof(uint16_t)];
_Static_assert(sizeof(ts_small_parse_table) == 309562, "ts_small_parse_table");

static uint32_t ts_small_parse_table_map[17152 / sizeof(uint32_t)];
_Static_assert(sizeof(ts_small_parse_table_map) == 17152, "ts_small_parse_table_map");

static TSParseActionEntry ts_parse_actions[118768 / sizeof(TSParseActionEntry)];
_Static_assert(sizeof(ts_parse_actions) == 118768, "ts_parse_actions");

enum ts_external_scanner_symbol_identifiers {
  ts_external_token__automatic_semicolon = 0,
  ts_external_token_multiline_comment = 1,
  ts_external_token__string_start = 2,
  ts_external_token__string_end = 3,
  ts_external_token_string_content = 4,
  ts_external_token__primary_constructor_keyword = 5,
  ts_external_token__import_dot = 6,
  ts_external_token__interpolation_expression_start = 7,
  ts_external_token__interpolation_identifier_start = 8,
  ts_external_token__by_delegation_hint = 9,
  ts_external_token__primary_constructor_hint = 10,
  ts_external_token__callable_reference_quest = 11,
  ts_external_token__comment_continuation_hint = 12,
  ts_external_token__try_clause_hint = 13,
  ts_external_token__backing_field_hint = 14,
  ts_external_token__expression_end_hint = 15,
  ts_external_token__delegate_start_hint = 16,
  ts_external_token__delegate_end_hint = 17,
  ts_external_token__quoted_identifier = 18,
  ts_external_token__call_lambda_hint = 19,
};

static const TSSymbol ts_external_scanner_symbol_map[EXTERNAL_TOKEN_COUNT] = {
  [ts_external_token__automatic_semicolon] = sym__automatic_semicolon,
  [ts_external_token_multiline_comment] = sym_multiline_comment,
  [ts_external_token__string_start] = sym__string_start,
  [ts_external_token__string_end] = sym__string_end,
  [ts_external_token_string_content] = sym_string_content,
  [ts_external_token__primary_constructor_keyword] = sym__primary_constructor_keyword,
  [ts_external_token__import_dot] = sym__import_dot,
  [ts_external_token__interpolation_expression_start] = sym__interpolation_expression_start,
  [ts_external_token__interpolation_identifier_start] = sym__interpolation_identifier_start,
  [ts_external_token__by_delegation_hint] = sym__by_delegation_hint,
  [ts_external_token__primary_constructor_hint] = sym__primary_constructor_hint,
  [ts_external_token__callable_reference_quest] = sym__callable_reference_quest,
  [ts_external_token__comment_continuation_hint] = sym__comment_continuation_hint,
  [ts_external_token__try_clause_hint] = sym__try_clause_hint,
  [ts_external_token__backing_field_hint] = sym__backing_field_hint,
  [ts_external_token__expression_end_hint] = sym__expression_end_hint,
  [ts_external_token__delegate_start_hint] = sym__delegate_start_hint,
  [ts_external_token__delegate_end_hint] = sym__delegate_end_hint,
  [ts_external_token__quoted_identifier] = sym__quoted_identifier,
  [ts_external_token__call_lambda_hint] = sym__call_lambda_hint,
};

static const bool ts_external_scanner_states[43][EXTERNAL_TOKEN_COUNT] = {
  [1] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__string_end] = true,
    [ts_external_token_string_content] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__import_dot] = true,
    [ts_external_token__interpolation_expression_start] = true,
    [ts_external_token__interpolation_identifier_start] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__primary_constructor_hint] = true,
    [ts_external_token__callable_reference_quest] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__try_clause_hint] = true,
    [ts_external_token__backing_field_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__delegate_start_hint] = true,
    [ts_external_token__delegate_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
    [ts_external_token__call_lambda_hint] = true,
  },
  [2] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [3] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [4] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__backing_field_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [5] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__primary_constructor_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [6] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [7] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__callable_reference_quest] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [8] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [9] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
    [ts_external_token__call_lambda_hint] = true,
  },
  [10] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__try_clause_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [11] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [12] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_start] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [13] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__backing_field_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [14] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [15] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__primary_constructor_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [16] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__backing_field_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [17] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__primary_constructor_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [18] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [19] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__callable_reference_quest] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [20] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__callable_reference_quest] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [21] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
    [ts_external_token__call_lambda_hint] = true,
  },
  [22] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__try_clause_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [23] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [24] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__quoted_identifier] = true,
    [ts_external_token__call_lambda_hint] = true,
  },
  [25] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__try_clause_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [26] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
    [ts_external_token__quoted_identifier] = true,
  },
  [27] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [28] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__backing_field_hint] = true,
  },
  [29] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__backing_field_hint] = true,
  },
  [30] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__primary_constructor_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [31] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__primary_constructor_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [32] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [33] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__primary_constructor_keyword] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [34] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__expression_end_hint] = true,
  },
  [35] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [36] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__by_delegation_hint] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [37] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__try_clause_hint] = true,
  },
  [38] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__string_end] = true,
    [ts_external_token_string_content] = true,
    [ts_external_token__interpolation_expression_start] = true,
    [ts_external_token__interpolation_identifier_start] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [39] = {
    [ts_external_token__automatic_semicolon] = true,
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__import_dot] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [40] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__callable_reference_quest] = true,
    [ts_external_token__comment_continuation_hint] = true,
  },
  [41] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__delegate_end_hint] = true,
  },
  [42] = {
    [ts_external_token_multiline_comment] = true,
    [ts_external_token__comment_continuation_hint] = true,
    [ts_external_token__delegate_start_hint] = true,
  },
};

#ifdef __cplusplus
extern "C" {
#endif
void *tree_sitter_kotlin_external_scanner_create(void);
void tree_sitter_kotlin_external_scanner_destroy(void *);
bool tree_sitter_kotlin_external_scanner_scan(void *, TSLexer *, const bool *);
unsigned tree_sitter_kotlin_external_scanner_serialize(void *, char *);
void tree_sitter_kotlin_external_scanner_deserialize(void *, const char *, unsigned);

#ifdef TREE_SITTER_HIDE_SYMBOLS
#define TS_PUBLIC
#elif defined(_WIN32)
#define TS_PUBLIC __declspec(dllexport)
#else
#define TS_PUBLIC __attribute__((visibility("default")))
#endif

TS_PUBLIC const TSLanguage *tree_sitter_kotlin(void) {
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
    .keyword_capture_token = sym__alpha_identifier,
    .external_scanner = {
      &ts_external_scanner_states[0][0],
      ts_external_scanner_symbol_map,
      tree_sitter_kotlin_external_scanner_create,
      tree_sitter_kotlin_external_scanner_destroy,
      tree_sitter_kotlin_external_scanner_scan,
      tree_sitter_kotlin_external_scanner_serialize,
      tree_sitter_kotlin_external_scanner_deserialize,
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
const struct yked_table yked_tables_kotlin[] = {
  { ts_parse_table, sizeof ts_parse_table },
  { ts_small_parse_table, sizeof ts_small_parse_table },
  { ts_small_parse_table_map, sizeof ts_small_parse_table_map },
  { ts_parse_actions, sizeof ts_parse_actions },
  { ts_lex_modes, sizeof ts_lex_modes },
  { ts_primary_state_ids, sizeof ts_primary_state_ids },
};
const unsigned long yked_tables_kotlin_count = 6;
