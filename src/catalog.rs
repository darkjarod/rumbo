//! The built-in catalogue: common meals, workouts and ready-made weekly plans, in English and
//! Spanish, plus the profile used to recommend one. Calories and macros are approximate values
//! for a normal portion; the plans follow standard guidance (Mediterranean-style eating with
//! enough protein; full-body or split strength work plus easy cardio), not a personal prescription.

use crate::db;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

/// key, English, Spanish, slot, kcal, protein, carbs, fat, ingredients (en), ingredients (es)
type Food = (&'static str, &'static str, &'static str, &'static str, i64, i64, i64, i64, &'static str, &'static str);
const FOODS: [Food; 84] = [
    ("b_oats", "Oats with milk, banana and nuts", "Avena con leche, plátano y frutos secos", "breakfast", 540, 20, 76, 17, "60 g oats, 250 ml semi-skimmed milk, 1 banana, 15 g nuts", "60 g de avena, 250 ml de leche semidesnatada, 1 plátano, 15 g de frutos secos"),
    ("b_yogurt", "Greek yogurt, fruit and granola", "Yogur griego con fruta y granola", "breakfast", 460, 17, 44, 24, "200 g Greek yogurt, 40 g granola, 100 g berries", "200 g de yogur griego, 40 g de granola, 100 g de frutos rojos"),
    ("b_eggs_toast", "Eggs on toast with tomato", "Huevos con tostada y tomate", "breakfast", 365, 21, 30, 17, "2 eggs, 2 slices wholemeal bread, 100 g tomato, 5 ml olive oil", "2 huevos, 2 rebanadas de pan integral, 100 g de tomate, 5 ml de aceite de oliva"),
    ("b_tostada", "Toast with olive oil, tomato and ham", "Tostada con aceite, tomate y jamón", "breakfast", 380, 19, 39, 16, "70 g bread, 10 ml olive oil, 80 g tomato, 40 g cured ham", "70 g de pan, 10 ml de aceite de oliva, 80 g de tomate, 40 g de jamón serrano"),
    ("b_omelette_fruit", "Cheese omelette with toast and fruit", "Tortilla francesa con queso, tostada y fruta", "breakfast", 470, 25, 32, 26, "2 eggs, 30 g cheese, 1 slice wholemeal bread, 1 piece of fruit, 5 ml olive oil", "2 huevos, 30 g de queso, 1 rebanada de pan integral, 1 pieza de fruta, 5 ml de aceite de oliva"),
    ("b_skyr_oats", "Overnight oats with skyr and berries", "Avena reposada con skyr y frutos rojos", "breakfast", 415, 33, 55, 6, "50 g oats, 200 g skyr, 100 ml semi-skimmed milk, 80 g berries, 5 g honey", "50 g de avena, 200 g de skyr, 100 ml de leche semidesnatada, 80 g de frutos rojos, 5 g de miel"),
    ("b_pbtoast", "Wholemeal toast with peanut butter and banana", "Tostadas integrales con crema de cacahuete y plátano", "breakfast", 405, 14, 56, 15, "2 slices wholemeal bread, 25 g peanut butter, 1 banana", "2 rebanadas de pan integral, 25 g de crema de cacahuete, 1 plátano"),
    ("b_turkey_toast", "Wholemeal toast with turkey, fresh cheese and fruit", "Tostadas integrales con pavo, queso fresco y fruta", "breakfast", 400, 26, 47, 11, "2 slices wholemeal bread, 60 g sliced turkey, 60 g fresh cheese, 1 piece of fruit", "2 rebanadas de pan integral, 60 g de pavo en lonchas, 60 g de queso fresco, 1 pieza de fruta"),
    ("b_scramble", "Scrambled eggs with spinach, toast and fruit", "Huevos revueltos con espinacas, tostadas y fruta", "breakfast", 520, 29, 46, 23, "3 eggs, 60 g spinach, 2 slices wholemeal bread, 5 ml olive oil, 1 piece of fruit", "3 huevos, 60 g de espinacas, 2 rebanadas de pan integral, 5 ml de aceite de oliva, 1 pieza de fruta"),
    ("b_pancakes", "Oat and banana pancakes with skyr", "Tortitas de avena y plátano con skyr", "breakfast", 545, 33, 70, 14, "50 g oats, 2 eggs, 1 banana, 100 g skyr, 10 g honey", "50 g de avena, 2 huevos, 1 plátano, 100 g de skyr, 10 g de miel"),
    ("b_porridge_protein", "Protein porridge with berries", "Gachas de avena con proteína y frutos rojos", "breakfast", 480, 36, 58, 10, "60 g oats, 250 ml semi-skimmed milk, 25 g whey protein, 80 g berries", "60 g de avena, 250 ml de leche semidesnatada, 25 g de proteína de suero, 80 g de frutos rojos"),
    ("b_avocado_egg", "Avocado toast with egg", "Tostadas de aguacate con huevo", "breakfast", 425, 22, 30, 23, "2 slices wholemeal bread, 70 g avocado, 2 eggs, 50 g tomato", "2 rebanadas de pan integral, 70 g de aguacate, 2 huevos, 50 g de tomate"),
    ("b_lc_eggs", "Eggs with avocado and tomato", "Huevos con aguacate y tomate", "breakfast", 415, 23, 8, 31, "3 eggs, 70 g avocado, 150 g tomato, 5 ml olive oil", "3 huevos, 70 g de aguacate, 150 g de tomate, 5 ml de aceite de oliva"),
    ("b_lc_yogurt", "Greek yogurt with nuts and berries", "Yogur griego con frutos secos y frutos rojos", "breakfast", 520, 22, 23, 38, "250 g Greek yogurt, 30 g nuts, 100 g berries", "250 g de yogur griego, 30 g de frutos secos, 100 g de frutos rojos"),
    ("l_chicken_rice", "Chicken, rice and vegetables", "Pollo con arroz y verduras", "lunch", 575, 43, 69, 13, "150 g chicken breast, 80 g rice (dry), 150 g vegetables, 10 ml olive oil", "150 g de pechuga de pollo, 80 g de arroz (en seco), 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_lentils", "Lentil stew with vegetables", "Lentejas estofadas con verduras", "lunch", 470, 24, 64, 11, "80 g lentils (dry), 150 g vegetables, 100 g potato, 10 ml olive oil", "80 g de lentejas (en seco), 150 g de verduras, 100 g de patata, 10 ml de aceite de oliva"),
    ("l_pasta_tuna", "Pasta with tuna and tomato", "Pasta con atún y tomate", "lunch", 570, 43, 74, 11, "90 g pasta (dry), 2 cans tuna in water, 100 g tomato sauce, 5 ml olive oil", "90 g de pasta (en seco), 2 latas de atún al natural, 100 g de salsa de tomate, 5 ml de aceite de oliva"),
    ("l_chickpea_tuna", "Chickpea salad with tuna", "Ensalada de garbanzos con atún", "lunch", 450, 32, 41, 15, "200 g cooked chickpeas, 1 can tuna in water, 100 g tomato, 80 g vegetables, 10 ml olive oil", "200 g de garbanzos cocidos, 1 lata de atún al natural, 100 g de tomate, 80 g de verduras, 10 ml de aceite de oliva"),
    ("l_turkey_wrap", "Turkey and avocado wrap", "Wrap de pavo y aguacate", "lunch", 415, 28, 37, 17, "1 wrap, 100 g sliced turkey, 70 g avocado, 60 g salad, 50 g tomato", "1 tortilla de trigo, 100 g de pavo en lonchas, 70 g de aguacate, 60 g de ensalada, 50 g de tomate"),
    ("l_beef_potato", "Lean beef, potato and vegetables", "Ternera magra con patata y verduras", "lunch", 520, 40, 49, 18, "150 g lean beef, 250 g potato, 150 g vegetables, 10 ml olive oil", "150 g de ternera magra, 250 g de patata, 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_paella", "Rice with chicken and vegetables, paella style", "Arroz con pollo y verduras", "lunch", 570, 36, 76, 13, "90 g rice (dry), 120 g chicken breast, 120 g vegetables, 10 ml olive oil", "90 g de arroz (en seco), 120 g de pechuga de pollo, 120 g de verduras, 10 ml de aceite de oliva"),
    ("l_quinoa_bowl", "Quinoa bowl with chicken and avocado", "Bol de quinoa con pollo y aguacate", "lunch", 580, 41, 48, 22, "70 g quinoa (dry), 120 g chicken breast, 70 g avocado, 120 g vegetables, 5 ml olive oil", "70 g de quinoa (en seco), 120 g de pechuga de pollo, 70 g de aguacate, 120 g de verduras, 5 ml de aceite de oliva"),
    ("l_bean_stew", "White beans with vegetables", "Alubias blancas con verduras", "lunch", 550, 28, 70, 12, "300 g cooked white beans, 150 g vegetables, 10 ml olive oil, 40 g bread", "300 g de alubias blancas cocidas, 150 g de verduras, 10 ml de aceite de oliva, 40 g de pan"),
    ("l_tofu", "Tofu stir-fry with rice and vegetables", "Salteado de tofu con arroz y verduras", "lunch", 585, 30, 67, 22, "150 g firm tofu, 70 g rice (dry), 200 g vegetables, 10 ml olive oil", "150 g de tofu firme, 70 g de arroz (en seco), 200 g de verduras, 10 ml de aceite de oliva"),
    ("l_veg_pasta", "Wholemeal pasta with vegetables and mozzarella", "Pasta integral con verduras y mozzarella", "lunch", 605, 26, 67, 23, "90 g wholemeal pasta (dry), 200 g vegetables, 60 g mozzarella, 10 ml olive oil", "90 g de pasta integral (en seco), 200 g de verduras, 60 g de mozzarella, 10 ml de aceite de oliva"),
    ("l_turkey_pasta", "Pasta with turkey mince and tomato", "Pasta con carne picada de pavo y tomate", "lunch", 635, 42, 80, 16, "90 g pasta (dry), 130 g turkey mince, 120 g tomato sauce, 80 g vegetables, 5 ml olive oil", "90 g de pasta (en seco), 130 g de carne picada de pavo, 120 g de salsa de tomate, 80 g de verduras, 5 ml de aceite de oliva"),
    ("l_chicken_couscous", "Chicken couscous with vegetables", "Cuscús de pollo con verduras", "lunch", 570, 45, 64, 13, "80 g couscous (dry), 140 g chicken breast, 150 g vegetables, 10 ml olive oil", "80 g de cuscús (en seco), 140 g de pechuga de pollo, 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_pork_rice", "Pork loin with rice and vegetables", "Lomo de cerdo con arroz y verduras", "lunch", 595, 39, 61, 20, "150 g pork loin, 70 g rice (dry), 150 g vegetables, 10 ml olive oil", "150 g de lomo de cerdo, 70 g de arroz (en seco), 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_cod_chickpeas", "Chickpeas with cod and spinach", "Garbanzos con bacalao y espinacas", "lunch", 530, 43, 44, 17, "250 g cooked chickpeas, 120 g cod, 100 g spinach, 10 ml olive oil", "250 g de garbanzos cocidos, 120 g de bacalao, 100 g de espinacas, 10 ml de aceite de oliva"),
    ("l_rice_egg", "Rice with tomato, two eggs and salad", "Arroz con tomate, dos huevos y ensalada", "lunch", 620, 22, 76, 24, "80 g rice (dry), 100 g tomato sauce, 2 eggs, 100 g salad, 10 ml olive oil", "80 g de arroz (en seco), 100 g de salsa de tomate, 2 huevos, 100 g de ensalada, 10 ml de aceite de oliva"),
    ("l_lentil_salad", "Lentil salad with egg and vegetables", "Ensalada de lentejas con huevo y verduras", "lunch", 560, 39, 46, 21, "250 g cooked lentils, 2 eggs, 120 g vegetables, 10 ml olive oil", "250 g de lentejas cocidas, 2 huevos, 120 g de verduras, 10 ml de aceite de oliva"),
    ("l_burrito_bowl", "Rice, beans and chicken bowl", "Bol de arroz, alubias y pollo", "lunch", 650, 46, 74, 14, "60 g rice (dry), 150 g cooked red beans, 120 g chicken breast, 100 g tomato, 70 g avocado", "60 g de arroz (en seco), 150 g de alubias rojas cocidas, 120 g de pechuga de pollo, 100 g de tomate, 70 g de aguacate"),
    ("l_potato_tuna", "Potato salad with tuna and egg", "Ensalada de patata con atún y huevo", "lunch", 600, 45, 58, 21, "300 g potato, 2 cans tuna in water, 1 egg, 100 g tomato, 60 g vegetables, 15 ml olive oil", "300 g de patata, 2 latas de atún al natural, 1 huevo, 100 g de tomate, 60 g de verduras, 15 ml de aceite de oliva"),
    ("l_quick_rice", "Ready-cooked rice with tuna and vegetables", "Arroz ya cocido con atún y verduras", "lunch", 620, 40, 84, 13, "250 g ready-cooked rice, 2 cans tuna in water, 100 g vegetables, 10 ml olive oil", "250 g de arroz ya cocido, 2 latas de atún al natural, 100 g de verduras, 10 ml de aceite de oliva"),
    ("l_tuna_rice", "Rice with tuna, egg and vegetables", "Arroz con atún, huevo y verduras", "lunch", 620, 46, 70, 17, "80 g rice (dry), 2 cans tuna in water, 1 egg, 150 g vegetables, 10 ml olive oil", "80 g de arroz (en seco), 2 latas de atún al natural, 1 huevo, 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_salmon_pasta", "Pasta with salmon and spinach", "Pasta con salmón y espinacas", "lunch", 590, 37, 58, 22, "80 g pasta (dry), 120 g salmon, 100 g spinach, 5 ml olive oil", "80 g de pasta (en seco), 120 g de salmón, 100 g de espinacas, 5 ml de aceite de oliva"),
    ("l_prawn_rice", "Rice with prawns and vegetables", "Arroz con gambas y verduras", "lunch", 575, 36, 78, 12, "90 g rice (dry), 150 g peeled prawns, 150 g vegetables, 10 ml olive oil", "90 g de arroz (en seco), 150 g de gambas peladas, 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_soy_bolognese", "Wholemeal pasta with soy bolognese", "Pasta integral con boloñesa de soja", "lunch", 670, 36, 83, 18, "90 g wholemeal pasta (dry), 40 g textured soy (dry), 150 g tomato sauce, 80 g vegetables, 10 ml olive oil", "90 g de pasta integral (en seco), 40 g de soja texturizada (en seco), 150 g de salsa de tomate, 80 g de verduras, 10 ml de aceite de oliva"),
    ("l_veg_burrito", "Rice, beans and egg bowl with avocado", "Bol de arroz, alubias y huevo con aguacate", "lunch", 730, 36, 82, 23, "60 g rice (dry), 200 g cooked red beans, 2 eggs, 100 g tomato, 70 g avocado", "60 g de arroz (en seco), 200 g de alubias rojas cocidas, 2 huevos, 100 g de tomate, 70 g de aguacate"),
    ("l_chickpea_feta", "Chickpea, feta and vegetable salad", "Ensalada de garbanzos, feta y verduras", "lunch", 585, 29, 51, 26, "250 g cooked chickpeas, 50 g feta cheese, 150 g vegetables, 10 ml olive oil", "250 g de garbanzos cocidos, 50 g de queso feta, 150 g de verduras, 10 ml de aceite de oliva"),
    ("l_chicken_salad_big", "Big chicken, avocado and feta salad", "Ensalada grande de pollo, aguacate y feta", "lunch", 645, 49, 10, 44, "160 g chicken breast, 70 g avocado, 40 g feta cheese, 200 g salad, 15 g nuts, 15 ml olive oil", "160 g de pechuga de pollo, 70 g de aguacate, 40 g de queso feta, 200 g de ensalada, 15 g de frutos secos, 15 ml de aceite de oliva"),
    ("l_beef_veg", "Lean beef with sautéed vegetables and avocado", "Ternera magra con verduras salteadas y aguacate", "lunch", 570, 45, 15, 35, "180 g lean beef, 300 g vegetables, 70 g avocado, 15 ml olive oil", "180 g de ternera magra, 300 g de verduras, 70 g de aguacate, 15 ml de aceite de oliva"),
    ("l_omelette_tuna", "Tuna omelette with a big salad", "Tortilla de atún con ensalada grande", "lunch", 530, 40, 9, 36, "3 eggs, 1 can tuna in water, 200 g salad, 70 g avocado, 10 ml olive oil", "3 huevos, 1 lata de atún al natural, 200 g de ensalada, 70 g de aguacate, 10 ml de aceite de oliva"),
    ("l_turkey_veg_cheese", "Turkey with vegetables and melted cheese", "Pavo con verduras y queso fundido", "lunch", 525, 57, 14, 26, "180 g turkey breast, 300 g vegetables, 30 g cheese, 15 ml olive oil", "180 g de pechuga de pavo, 300 g de verduras, 30 g de queso, 15 ml de aceite de oliva"),
    ("d_salmon", "Salmon, potatoes and salad", "Salmón con patatas y ensalada", "dinner", 600, 37, 47, 29, "150 g salmon, 250 g potato, 150 g salad, 10 ml olive oil", "150 g de salmón, 250 g de patata, 150 g de ensalada, 10 ml de aceite de oliva"),
    ("d_hake", "White fish with vegetables and potato", "Merluza con verduras y patata", "dinner", 455, 42, 43, 12, "200 g hake, 200 g potato, 200 g vegetables, 10 ml olive oil", "200 g de merluza, 200 g de patata, 200 g de verduras, 10 ml de aceite de oliva"),
    ("d_omelette3", "Three-egg omelette with salad and bread", "Tortilla francesa de tres huevos con ensalada y pan", "dinner", 450, 26, 26, 26, "3 eggs, 150 g salad, 10 ml olive oil, 40 g bread", "3 huevos, 150 g de ensalada, 10 ml de aceite de oliva, 40 g de pan"),
    ("d_chicken_salad", "Grilled chicken salad", "Ensalada de pollo a la plancha", "dinner", 410, 40, 23, 18, "150 g chicken breast, 250 g salad, 15 ml olive oil, 30 g bread", "150 g de pechuga de pollo, 250 g de ensalada, 15 ml de aceite de oliva, 30 g de pan"),
    ("d_tortilla", "Spanish omelette with salad", "Tortilla de patatas con ensalada", "dinner", 460, 20, 39, 25, "2 eggs, 200 g potato, 15 ml olive oil, 150 g salad", "2 huevos, 200 g de patata, 15 ml de aceite de oliva, 150 g de ensalada"),
    ("d_turkey_veg", "Turkey with sautéed vegetables and sweet potato", "Pavo con verduras salteadas y boniato", "dinner", 475, 43, 49, 11, "150 g turkey breast, 200 g sweet potato, 200 g vegetables, 10 ml olive oil", "150 g de pechuga de pavo, 200 g de boniato, 200 g de verduras, 10 ml de aceite de oliva"),
    ("d_veg_soup_egg", "Vegetable soup with two boiled eggs and bread", "Crema de verduras con dos huevos cocidos y pan", "dinner", 525, 26, 54, 21, "350 g vegetables, 100 g potato, 2 eggs, 10 ml olive oil, 40 g bread", "350 g de verduras, 100 g de patata, 2 huevos, 10 ml de aceite de oliva, 40 g de pan"),
    ("d_shrimp", "Prawn stir-fry with vegetables and noodles", "Salteado de gambas con verduras y fideos", "dinner", 485, 35, 58, 12, "150 g peeled prawns, 60 g rice noodles (dry), 200 g vegetables, 10 ml olive oil", "150 g de gambas peladas, 60 g de fideos de arroz (en seco), 200 g de verduras, 10 ml de aceite de oliva"),
    ("d_sardines", "Sardines with tomato salad and bread", "Sardinas con ensalada de tomate y pan", "dinner", 430, 26, 33, 21, "1 can sardines, 200 g tomato, 10 ml olive oil, 50 g bread", "1 lata de sardinas, 200 g de tomate, 10 ml de aceite de oliva, 50 g de pan"),
    ("d_chickpea_curry", "Chickpea and spinach curry with rice", "Curry de garbanzos y espinacas con arroz", "dinner", 620, 23, 84, 18, "200 g cooked chickpeas, 100 g spinach, 100 g tomato sauce, 50 g rice (dry), 10 ml olive oil", "200 g de garbanzos cocidos, 100 g de espinacas, 100 g de salsa de tomate, 50 g de arroz (en seco), 10 ml de aceite de oliva"),
    ("d_cod_veg", "Baked cod with vegetables", "Bacalao al horno con verduras", "dinner", 395, 46, 14, 16, "220 g cod, 300 g vegetables, 15 ml olive oil", "220 g de bacalao, 300 g de verduras, 15 ml de aceite de oliva"),
    ("d_chicken_veg", "Chicken with roasted vegetables", "Pollo con verduras asadas", "dinner", 400, 45, 14, 18, "170 g chicken breast, 300 g vegetables, 15 ml olive oil", "170 g de pechuga de pollo, 300 g de verduras, 15 ml de aceite de oliva"),
    ("d_turkey_burger", "Turkey burger with potato and salad", "Hamburguesa de pavo con patata y ensalada", "dinner", 445, 37, 38, 16, "150 g turkey mince, 200 g potato, 150 g salad, 10 ml olive oil", "150 g de carne picada de pavo, 200 g de patata, 150 g de ensalada, 10 ml de aceite de oliva"),
    ("d_tuna_salad", "Tuna and egg salad with bread", "Ensalada de atún y huevo con pan", "dinner", 470, 44, 34, 17, "2 cans tuna in water, 1 egg, 250 g salad, 10 ml olive oil, 50 g bread", "2 latas de atún al natural, 1 huevo, 250 g de ensalada, 10 ml de aceite de oliva, 50 g de pan"),
    ("d_mackerel", "Mackerel with tomato, avocado and bread", "Caballa con tomate, aguacate y pan", "dinner", 430, 26, 34, 21, "1 can mackerel, 200 g tomato, 70 g avocado, 50 g bread", "1 lata de caballa, 200 g de tomate, 70 g de aguacate, 50 g de pan"),
    ("d_scramble_prawn", "Scrambled eggs with prawns and vegetables", "Revuelto de gambas y verduras", "dinner", 475, 38, 29, 22, "2 eggs, 100 g peeled prawns, 150 g vegetables, 10 ml olive oil, 40 g bread", "2 huevos, 100 g de gambas peladas, 150 g de verduras, 10 ml de aceite de oliva, 40 g de pan"),
    ("d_gazpacho_omelette", "Gazpacho with a two-egg omelette and bread", "Gazpacho con tortilla francesa de dos huevos y pan", "dinner", 465, 21, 39, 24, "300 ml gazpacho, 2 eggs, 5 ml olive oil, 50 g bread", "300 ml de gazpacho, 2 huevos, 5 ml de aceite de oliva, 50 g de pan"),
    ("d_tofu_veg", "Tofu with vegetables and quinoa", "Tofu con verduras y quinoa", "dinner", 575, 37, 44, 27, "180 g firm tofu, 50 g quinoa (dry), 250 g vegetables, 10 ml olive oil", "180 g de tofu firme, 50 g de quinoa (en seco), 250 g de verduras, 10 ml de aceite de oliva"),
    ("d_bean_soup", "Vegetable soup with white beans and egg", "Sopa de verduras con alubias blancas y huevo", "dinner", 460, 27, 42, 16, "300 g vegetables, 200 g cooked white beans, 1 egg, 10 ml olive oil", "300 g de verduras, 200 g de alubias blancas cocidas, 1 huevo, 10 ml de aceite de oliva"),
    ("d_veg_omelette", "Vegetable and cheese omelette with salad and bread", "Tortilla de verduras y queso con ensalada y pan", "dinner", 610, 37, 34, 36, "3 eggs, 150 g vegetables, 30 g cheese, 150 g salad, 10 ml olive oil, 40 g bread", "3 huevos, 150 g de verduras, 30 g de queso, 150 g de ensalada, 10 ml de aceite de oliva, 40 g de pan"),
    ("d_salmon_veg", "Salmon with vegetables and avocado", "Salmón con verduras y aguacate", "dinner", 565, 39, 15, 37, "160 g salmon, 300 g vegetables, 70 g avocado, 5 ml olive oil", "160 g de salmón, 300 g de verduras, 70 g de aguacate, 5 ml de aceite de oliva"),
    ("d_pork_salad", "Pork loin with salad and bread", "Lomo de cerdo con ensalada y pan", "dinner", 470, 38, 32, 20, "150 g pork loin, 200 g salad, 10 ml olive oil, 50 g bread", "150 g de lomo de cerdo, 200 g de ensalada, 10 ml de aceite de oliva, 50 g de pan"),
    ("d_chicken_wrap", "Chicken and avocado wraps", "Wraps de pollo y aguacate", "dinner", 635, 43, 64, 21, "2 wraps, 130 g chicken breast, 100 g salad, 70 g avocado", "2 tortillas de trigo, 130 g de pechuga de pollo, 100 g de ensalada, 70 g de aguacate"),
    ("s_fruit_nuts", "Fruit and a handful of nuts", "Fruta y un puñado de frutos secos", "snack", 230, 6, 20, 14, "1 piece of fruit, 25 g nuts", "1 pieza de fruta, 25 g de frutos secos"),
    ("s_shake", "Protein shake with banana", "Batido de proteína con plátano", "snack", 220, 25, 29, 2, "30 g whey protein, 1 banana", "30 g de proteína de suero, 1 plátano"),
    ("s_skyr", "High-protein yogurt", "Yogur alto en proteína", "snack", 95, 16, 6, 0, "150 g skyr", "150 g de skyr"),
    ("s_tuna_sandwich", "Tuna sandwich", "Sándwich de atún", "snack", 225, 21, 28, 3, "2 slices wholemeal bread, 1 can tuna in water, 50 g tomato", "2 rebanadas de pan integral, 1 lata de atún al natural, 50 g de tomate"),
    ("s_cheese_toast", "Fresh cheese on toast with tomato", "Tostada con queso fresco y tomate", "snack", 225, 13, 17, 12, "1 slice wholemeal bread, 80 g fresh cheese, 50 g tomato", "1 rebanada de pan integral, 80 g de queso fresco, 50 g de tomate"),
    ("s_coffee", "Coffee with milk", "Café con leche", "snack", 70, 5, 7, 2, "150 ml semi-skimmed milk", "150 ml de leche semidesnatada"),
    ("s_hummus", "Hummus with carrot sticks and bread", "Hummus con zanahoria y pan", "snack", 290, 9, 34, 12, "60 g hummus, 1 carrot, 40 g bread", "60 g de hummus, 1 zanahoria, 40 g de pan"),
    ("s_cottage_fruit", "Cottage cheese with fruit", "Requesón con fruta", "snack", 225, 18, 23, 6, "150 g cottage cheese, 1 piece of fruit", "150 g de requesón, 1 pieza de fruta"),
    ("s_banana_pb", "Banana with peanut butter", "Plátano con crema de cacahuete", "snack", 195, 5, 29, 8, "1 banana, 15 g peanut butter", "1 plátano, 15 g de crema de cacahuete"),
    ("s_ham_sandwich", "Small ham sandwich", "Bocadillo pequeño de jamón", "snack", 265, 18, 33, 6, "60 g bread, 40 g cured ham, 50 g tomato", "60 g de pan, 40 g de jamón serrano, 50 g de tomate"),
    ("s_smoothie", "Big smoothie: milk, oats, banana, peanut butter and protein", "Batido grande: leche, avena, plátano, crema de cacahuete y proteína", "snack", 580, 40, 69, 17, "300 ml semi-skimmed milk, 40 g oats, 1 banana, 15 g peanut butter, 25 g whey protein", "300 ml de leche semidesnatada, 40 g de avena, 1 plátano, 15 g de crema de cacahuete, 25 g de proteína de suero"),
    ("s_yogurt_nuts", "Greek yogurt with nuts and honey", "Yogur griego con frutos secos y miel", "snack", 280, 12, 12, 21, "150 g Greek yogurt, 15 g nuts, 5 g honey", "150 g de yogur griego, 15 g de frutos secos, 5 g de miel"),
    ("s_rice_cakes", "Rice cakes with turkey and fresh cheese", "Tortitas de arroz con pavo y queso fresco", "snack", 235, 18, 22, 8, "3 rice cakes, 50 g sliced turkey, 50 g fresh cheese", "3 tortitas de arroz, 50 g de pavo en lonchas, 50 g de queso fresco"),
    ("s_eggs", "Two boiled eggs and fruit", "Dos huevos cocidos y fruta", "snack", 235, 15, 19, 11, "2 eggs, 1 piece of fruit", "2 huevos, 1 pieza de fruta"),
    ("s_skyr_fruit_oats", "Skyr with fruit and oats", "Skyr con fruta y avena", "snack", 280, 26, 38, 2, "200 g skyr, 1 piece of fruit, 20 g oats", "200 g de skyr, 1 pieza de fruta, 20 g de avena"),
    ("s_choc_nuts", "Dark chocolate and nuts", "Chocolate negro y frutos secos", "snack", 240, 6, 9, 19, "20 g dark chocolate, 20 g nuts", "20 g de chocolate negro, 20 g de frutos secos"),
    ("s_cheese_nuts", "Cheese and nuts", "Queso y frutos secos", "snack", 240, 12, 2, 20, "30 g cheese, 20 g nuts", "30 g de queso, 20 g de frutos secos"),
];

/// key, English, Spanish, type, minutes, effort, exercises (en), exercises (es)
type Workout = (&'static str, &'static str, &'static str, &'static str, i64, &'static str, &'static str, &'static str);
const WORKOUTS: [Workout; 23] = [
    ("full_a", "Full body A", "Cuerpo completo A", "strength", 55, "medium", "Squat 3x8\nBench press 3x8\nBarbell row 3x8\nPlank 3x40 s", "Sentadilla 3x8\nPress de banca 3x8\nRemo con barra 3x8\nPlancha 3x40 s"),
    ("full_b", "Full body B", "Cuerpo completo B", "strength", 55, "medium", "Deadlift 3x5\nOverhead press 3x8\nLat pulldown or pull-ups 3x8\nLunges 3x10 each leg", "Peso muerto 3x5\nPress militar 3x8\nJalón al pecho o dominadas 3x8\nZancadas 3x10 por pierna"),
    ("upper", "Upper body", "Tren superior", "strength", 55, "medium", "Bench press 4x8\nBarbell row 4x8\nOverhead press 3x10\nLat pulldown 3x10\nBiceps curl 2x12\nTriceps pushdown 2x12", "Press de banca 4x8\nRemo con barra 4x8\nPress militar 3x10\nJalón al pecho 3x10\nCurl de bíceps 2x12\nExtensión de tríceps 2x12"),
    ("lower", "Lower body", "Tren inferior", "strength", 55, "hard", "Squat 4x8\nRomanian deadlift 3x10\nLeg press 3x12\nLeg curl 3x12\nCalf raises 3x15\nPlank 3x40 s", "Sentadilla 4x8\nPeso muerto rumano 3x10\nPrensa 3x12\nCurl femoral 3x12\nGemelos 3x15\nPlancha 3x40 s"),
    ("push", "Push", "Empuje", "strength", 50, "medium", "Bench press 4x8\nOverhead press 3x10\nIncline dumbbell press 3x10\nTriceps pushdown 3x12\nLateral raises 3x15", "Press de banca 4x8\nPress militar 3x10\nPress inclinado con mancuernas 3x10\nExtensión de tríceps 3x12\nElevaciones laterales 3x15"),
    ("pull", "Pull", "Tirón", "strength", 50, "medium", "Deadlift 3x5\nPull-ups 4x as many as you can\nBarbell row 3x10\nFace pulls 3x15\nBiceps curl 3x12", "Peso muerto 3x5\nDominadas 4x las que puedas\nRemo con barra 3x10\nFace pull 3x15\nCurl de bíceps 3x12"),
    ("legs", "Legs", "Pierna", "strength", 55, "hard", "Squat 4x8\nRomanian deadlift 3x10\nLeg press 3x12\nCalf raises 4x15\nHanging knee raises 3x12", "Sentadilla 4x8\nPeso muerto rumano 3x10\nPrensa 3x12\nGemelos 4x15\nElevaciones de rodillas colgado 3x12"),
    ("home", "Home bodyweight circuit", "Circuito en casa sin material", "strength", 25, "medium", "4 rounds:\n10 push-ups\n15 squats\n10 lunges each leg\n30 s plank", "4 rondas:\n10 flexiones\n15 sentadillas\n10 zancadas por pierna\n30 s de plancha"),
    ("core", "Core and stretching", "Core y estiramientos", "mobility", 20, "easy", "Plank 3x40 s\nSide plank 2x30 s each side\nDead bug 3x10\nGlute bridge 3x15\n5 min stretching", "Plancha 3x40 s\nPlancha lateral 2x30 s por lado\nDead bug 3x10\nPuente de glúteo 3x15\n5 min de estiramientos"),
    ("run_easy", "Easy run", "Carrera suave", "cardio", 30, "easy", "30 min at a pace where you can still talk", "30 min a un ritmo al que puedas hablar"),
    ("intervals", "Intervals", "Series", "cardio", 30, "hard", "10 min warm-up\n6 x (1 min fast, 2 min easy)\n5 min cool-down", "10 min de calentamiento\n6 x (1 min rápido, 2 min suave)\n5 min de vuelta a la calma"),
    ("run_long", "Long run", "Tirada larga", "cardio", 50, "medium", "50 min easy and steady; walk a minute when you need it", "50 min suaves y constantes; camina un minuto cuando lo necesites"),
    ("walk", "Long walk", "Caminata larga", "cardio", 45, "easy", "45 min brisk walk", "45 min caminando a paso ligero"),
    ("roman_full", "Roman chair: full body", "Silla romana: cuerpo completo", "strength", 40, "medium", "Dips 4x6-10\nKnee raises on the chair 4x12\nPull-ups or inverted rows 4x as many as you can\nPush-ups 3x15\nSquats 4x20\nStraight leg raises 3x8", "Fondos en paralelas 4x6-10\nElevaciones de rodillas en la silla 4x12\nDominadas o remo invertido 4x las que puedas\nFlexiones 3x15\nSentadillas 4x20\nElevaciones de piernas rectas 3x8"),
    ("cali_push", "Calisthenics: push", "Calistenia: empuje", "strength", 40, "medium", "Dips 4x6-10\nPush-ups 3x12\nPike push-ups 3x8\nDiamond push-ups 3x10\nPlank 3x40 s", "Fondos en paralelas 4x6-10\nFlexiones 3x12\nFlexiones en pica 3x8\nFlexiones diamante 3x10\nPlancha 3x40 s"),
    ("cali_pull", "Calisthenics: pull", "Calistenia: tirón", "strength", 40, "medium", "Pull-ups 4x as many as you can (slow negatives if you cannot do one yet)\nInverted rows 4x10\nChin-ups 3x as many as you can\nDead hang 3x30 s\nReverse plank 3x30 s", "Dominadas 4x las que puedas (negativas lentas si aún no sale ninguna)\nRemo invertido 4x10\nDominadas supinas 3x las que puedas\nColgarse de la barra 3x30 s\nPlancha invertida 3x30 s"),
    ("cali_legs", "Calisthenics: legs and core", "Calistenia: pierna y core", "strength", 40, "hard", "Bulgarian split squat 3x10 each leg\nAssisted single-leg squat 3x6 each leg\nLunges 3x12 each leg\nSingle-leg glute bridge 3x12\nLeg raises on the chair 4x10\nKnee raises 3x15", "Sentadilla búlgara 3x10 por pierna\nSentadilla a una pierna asistida 3x6 por pierna\nZancadas 3x12 por pierna\nPuente de glúteo a una pierna 3x12\nElevaciones de piernas en la silla 4x10\nElevaciones de rodillas 3x15"),
    ("cali_skills", "Calisthenics: technique", "Calistenia: técnica", "mobility", 25, "easy", "Wall handstand hold 5x20 s\nL-sit or tuck hold on the bars 5x10 s\nHollow body hold 4x30 s\nScapular pull-ups 3x10\nWrist and shoulder mobility 5 min", "Pino contra la pared 5x20 s\nL-sit o rodillas al pecho en las paralelas 5x10 s\nHollow body 4x30 s\nDominadas escapulares 3x10\nMovilidad de muñecas y hombros 5 min"),
    ("db_full", "Dumbbells: full body", "Mancuernas: cuerpo completo", "strength", 45, "medium", "Goblet squat 4x10\nDumbbell floor or bench press 4x10\nOne-arm row 4x10 each side\nDumbbell Romanian deadlift 3x12\nShoulder press 3x10\nBiceps curl 2x12", "Sentadilla goblet 4x10\nPress con mancuernas en suelo o banco 4x10\nRemo a una mano 4x10 por lado\nPeso muerto rumano con mancuernas 3x12\nPress de hombros 3x10\nCurl de bíceps 2x12"),
    ("db_upper", "Dumbbells: upper body", "Mancuernas: tren superior", "strength", 40, "medium", "Dumbbell floor or bench press 4x10\nOne-arm row 4x10 each side\nShoulder press 3x10\nLateral raises 3x15\nBiceps curl 3x12\nOverhead triceps extension 3x12", "Press con mancuernas en suelo o banco 4x10\nRemo a una mano 4x10 por lado\nPress de hombros 3x10\nElevaciones laterales 3x15\nCurl de bíceps 3x12\nExtensión de tríceps sobre la cabeza 3x12"),
    ("kb_full", "Kettlebell: full body", "Pesa rusa: cuerpo completo", "strength", 35, "medium", "Kettlebell swing 5x15\nGoblet squat 4x10\nClean and press 4x6 each side\nOne-arm row 3x10 each side\nFarmer carry 4x30 s", "Swing con pesa rusa 5x15\nSentadilla goblet 4x10\nCargada y press 4x6 por lado\nRemo a una mano 3x10 por lado\nPaseo del granjero 4x30 s"),
    ("kb_cond", "Kettlebell: conditioning", "Pesa rusa: acondicionamiento", "cardio", 20, "hard", "10 rounds: 15 swings, 30 s rest\nTurkish get-up 3x2 each side\nHalo 3x10", "10 rondas: 15 swings, 30 s de descanso\nLevantamiento turco 3x2 por lado\nHalo 3x10"),
    ("mobility", "Mobility", "Movilidad", "mobility", 15, "easy", "Hips, hamstrings, upper back and shoulders, about 2 min each", "Caderas, isquiotibiales, espalda alta y hombros, unos 2 min cada zona"),
];

/// key, kind, English, Spanish, about (en), about (es), Monday to Sunday as lists of keys
type Plan = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, [&'static [&'static str]; 7]);
const PLANS: [Plan; 22] = [
    ("meal_cut", "meal", "Fat loss, high protein", "Perder grasa, alto en proteína",
     "Lighter days with plenty of protein to keep muscle while losing fat. Five small meals so you do not get hungry.",
     "Días más ligeros con mucha proteína para conservar músculo mientras pierdes grasa. Cinco comidas pequeñas para no pasar hambre.",
     [&["b_skyr_oats", "l_chicken_rice", "s_skyr", "d_hake", "s_fruit_nuts"], &["b_eggs_toast", "l_chickpea_tuna", "s_cottage_fruit", "d_chicken_veg", "s_shake"], &["b_porridge_protein", "l_turkey_pasta", "s_eggs", "d_cod_veg", "s_skyr"], &["b_turkey_toast", "l_lentil_salad", "s_shake", "d_scramble_prawn", "s_fruit_nuts"], &["b_skyr_oats", "l_beef_potato", "s_rice_cakes", "d_tuna_salad", "s_skyr"], &["b_omelette_fruit", "l_prawn_rice", "s_cottage_fruit", "d_turkey_veg", "s_yogurt_nuts"], &["b_avocado_egg", "l_paella", "s_skyr_fruit_oats", "d_salmon_veg"]]),
    ("meal_balanced", "meal", "Balanced Mediterranean week", "Semana mediterránea equilibrada",
     "Everyday Mediterranean food to hold your weight and eat well: legumes, fish, rice, eggs, fruit and nuts. A different lunch and dinner every day.",
     "Comida mediterránea de diario para mantener el peso y comer bien: legumbres, pescado, arroz, huevos, fruta y frutos secos. Comida y cena distintas cada día.",
     [&["b_oats", "l_lentils", "s_fruit_nuts", "d_hake", "s_ham_sandwich"], &["b_tostada", "l_chicken_rice", "s_yogurt_nuts", "d_tortilla", "s_cottage_fruit"], &["b_yogurt", "l_pasta_tuna", "s_ham_sandwich", "d_chicken_salad", "s_fruit_nuts"], &["b_pbtoast", "l_cod_chickpeas", "s_skyr_fruit_oats", "d_gazpacho_omelette", "s_choc_nuts"], &["b_oats", "l_pork_rice", "s_fruit_nuts", "d_sardines", "s_tuna_sandwich"], &["b_eggs_toast", "l_paella", "s_hummus", "d_salmon", "s_yogurt_nuts"], &["b_tostada", "l_beef_potato", "s_fruit_nuts", "d_veg_soup_egg", "s_cheese_toast"]]),
    ("meal_muscle", "meal", "Muscle gain", "Ganar músculo",
     "More food and more protein for training hard: bigger lunches and a large smoothie every day.",
     "Más comida y más proteína para entrenar fuerte: comidas más grandes y un batido grande cada día.",
     [&["b_oats", "l_chicken_rice", "s_smoothie", "d_salmon", "s_tuna_sandwich", "s_banana_pb"], &["b_scramble", "l_turkey_pasta", "s_smoothie", "d_turkey_veg", "s_ham_sandwich", "s_yogurt_nuts"], &["b_pancakes", "l_beef_potato", "s_smoothie", "d_shrimp", "s_tuna_sandwich", "s_fruit_nuts"], &["b_porridge_protein", "l_burrito_bowl", "s_smoothie", "d_chicken_wrap", "s_skyr_fruit_oats", "s_banana_pb"], &["b_oats", "l_pork_rice", "s_smoothie", "d_hake", "s_ham_sandwich", "s_fruit_nuts"], &["b_pbtoast", "l_paella", "s_smoothie", "d_turkey_burger", "s_tuna_sandwich", "s_yogurt_nuts"], &["b_scramble", "l_salmon_pasta", "s_smoothie", "d_tortilla", "s_cottage_fruit", "s_banana_pb"]]),
    ("meal_veggie", "meal", "Vegetarian week", "Semana vegetariana",
     "No meat or fish. Protein comes from eggs, dairy, legumes, tofu and soy.",
     "Sin carne ni pescado. La proteína viene de huevos, lácteos, legumbres, tofu y soja.",
     [&["b_oats", "l_lentils", "s_shake", "d_veg_omelette", "s_hummus"], &["b_skyr_oats", "l_tofu", "s_cottage_fruit", "d_chickpea_curry", "s_yogurt_nuts"], &["b_eggs_toast", "l_soy_bolognese", "s_skyr_fruit_oats", "d_veg_soup_egg", "s_fruit_nuts"], &["b_yogurt", "l_veg_burrito", "s_shake", "d_tofu_veg", "s_cheese_toast"], &["b_pancakes", "l_chickpea_feta", "s_cottage_fruit", "d_tortilla", "s_banana_pb"], &["b_avocado_egg", "l_veg_pasta", "s_skyr", "d_bean_soup", "s_choc_nuts"], &["b_omelette_fruit", "l_bean_stew", "s_smoothie", "d_omelette3", "s_fruit_nuts"]]),
    ("meal_quick", "meal", "Quick, hardly any cooking", "Rápido, casi sin cocinar",
     "Tins, eggs, bread, yogurt, wraps and salads: meals ready in ten minutes for weeks with no time.",
     "Latas, huevos, pan, yogur, wraps y ensaladas: comidas listas en diez minutos para semanas sin tiempo.",
     [&["b_yogurt", "l_chickpea_tuna", "s_fruit_nuts", "d_omelette3", "s_ham_sandwich"], &["b_tostada", "l_turkey_wrap", "s_shake", "d_sardines", "s_yogurt_nuts"], &["b_pbtoast", "l_lentil_salad", "s_skyr", "d_tuna_salad", "s_banana_pb"], &["b_turkey_toast", "l_quick_rice", "s_rice_cakes", "d_mackerel", "s_fruit_nuts"], &["b_yogurt", "l_pasta_tuna", "s_cottage_fruit", "d_gazpacho_omelette", "s_ham_sandwich"], &["b_eggs_toast", "l_chickpea_feta", "s_hummus", "d_chicken_wrap", "s_shake"], &["b_pbtoast", "l_turkey_wrap", "s_eggs", "d_scramble_prawn", "s_tuna_sandwich"]]),
    ("meal_active", "meal", "High protein for training", "Alto en proteína para entrenar",
     "For weeks with three or more sessions: enough food to recover and a lot of protein, without going into a big surplus.",
     "Para semanas con tres o más entrenos: comida suficiente para recuperar y mucha proteína, sin pasarse de calorías.",
     [&["b_oats", "l_chicken_rice", "s_shake", "d_salmon", "s_tuna_sandwich"], &["b_skyr_oats", "l_beef_potato", "s_smoothie", "d_turkey_veg", "s_cottage_fruit"], &["b_scramble", "l_tuna_rice", "s_shake", "d_hake", "s_ham_sandwich"], &["b_porridge_protein", "l_quinoa_bowl", "s_skyr_fruit_oats", "d_chicken_wrap", "s_yogurt_nuts"], &["b_pancakes", "l_turkey_pasta", "s_tuna_sandwich", "d_shrimp", "s_shake"], &["b_oats", "l_paella", "s_rice_cakes", "d_turkey_burger", "s_cottage_fruit"], &["b_omelette_fruit", "l_burrito_bowl", "s_smoothie", "d_cod_veg", "s_fruit_nuts"]]),
    ("meal_lowcarb", "meal", "Lower carb", "Bajo en hidratos",
     "Less bread, pasta and rice; more vegetables, protein and good fats. Not keto: legumes, fruit and a little bread stay.",
     "Menos pan, pasta y arroz; más verdura, proteína y grasas buenas. No es keto: quedan legumbres, fruta y algo de pan.",
     [&["b_lc_eggs", "l_chicken_salad_big", "s_cheese_nuts", "d_salmon_veg", "s_skyr"], &["b_lc_yogurt", "l_beef_veg", "s_eggs", "d_cod_veg", "s_fruit_nuts"], &["b_lc_eggs", "l_omelette_tuna", "s_yogurt_nuts", "d_chicken_veg", "s_cottage_fruit"], &["b_lc_yogurt", "l_turkey_veg_cheese", "s_cheese_nuts", "d_scramble_prawn", "s_skyr"], &["b_lc_eggs", "l_lentil_salad", "s_eggs", "d_tuna_salad", "s_fruit_nuts"], &["b_lc_yogurt", "l_chickpea_tuna", "s_cheese_nuts", "d_pork_salad", "s_skyr"], &["b_avocado_egg", "l_chickpea_feta", "s_cottage_fruit", "d_veg_omelette", "s_fruit_nuts"]]),
    ("meal_pesc", "meal", "Fish, no meat", "Con pescado, sin carne",
     "Fish or seafood most days, plus eggs, dairy and legumes. No meat.",
     "Pescado o marisco casi todos los días, más huevos, lácteos y legumbres. Sin carne.",
     [&["b_oats", "l_tuna_rice", "s_fruit_nuts", "d_hake", "s_yogurt_nuts"], &["b_eggs_toast", "l_lentils", "s_cottage_fruit", "d_salmon", "s_hummus"], &["b_skyr_oats", "l_salmon_pasta", "s_eggs", "d_veg_soup_egg", "s_fruit_nuts"], &["b_avocado_egg", "l_cod_chickpeas", "s_skyr_fruit_oats", "d_shrimp", "s_choc_nuts"], &["b_yogurt", "l_prawn_rice", "s_tuna_sandwich", "d_veg_omelette", "s_fruit_nuts"], &["b_pbtoast", "l_chickpea_tuna", "s_shake", "d_sardines", "s_cheese_toast"], &["b_pancakes", "l_veg_pasta", "s_cottage_fruit", "d_cod_veg", "s_yogurt_nuts"]]),
    ("meal_budget", "meal", "Cheap and batch-cooked", "Barato y de táper",
     "Lentils, rice, eggs, chicken and tins. Lunches repeat two days running so you cook once and take the rest in a box.",
     "Lentejas, arroz, huevos, pollo y latas. Las comidas se repiten dos días seguidos para cocinar una vez y llevar el resto en táper.",
     [&["b_oats", "l_lentils", "s_fruit_nuts", "d_omelette3", "s_ham_sandwich"], &["b_tostada", "l_lentils", "s_banana_pb", "d_tuna_salad", "s_skyr"], &["b_oats", "l_chicken_rice", "s_eggs", "d_tortilla", "s_fruit_nuts"], &["b_pbtoast", "l_chicken_rice", "s_cheese_toast", "d_sardines", "s_banana_pb"], &["b_oats", "l_pasta_tuna", "s_fruit_nuts", "d_veg_soup_egg", "s_ham_sandwich"], &["b_eggs_toast", "l_rice_egg", "s_hummus", "d_chicken_salad", "s_skyr"], &["b_tostada", "l_bean_stew", "s_fruit_nuts", "d_gazpacho_omelette", "s_tuna_sandwich"]]),
    ("train_cali_3", "training", "Calisthenics at home with a Roman chair, 3 days", "Calistenia en casa con silla romana, 3 días",
     "Push, pull and legs with your own weight: dips and leg raises on the chair, pull-ups or rows, single-leg work.",
     "Empuje, tirón y pierna con tu propio peso: fondos y elevaciones en la silla, dominadas o remos, trabajo a una pierna.",
     [&["cali_push"], &[], &["cali_pull"], &[], &["cali_legs"], &["walk"], &[]]),
    ("train_cali_4", "training", "Calisthenics, 4 days", "Calistenia, 4 días",
     "One more day and a short technique session (handstand, L-sit) once three days feel easy.",
     "Un día más y una sesión corta de técnica (pino, L-sit) cuando tres días se quedan cortos.",
     [&["cali_push"], &["cali_legs"], &[], &["cali_pull"], &["roman_full"], &[], &["cali_skills"]]),
    ("train_home_weights", "training", "At home with dumbbells and a kettlebell, 3 days", "En casa con mancuernas y pesa rusa, 3 días",
     "Full-body strength with what fits in a corner of the room, plus a short, hard kettlebell day.",
     "Fuerza de cuerpo completo con lo que cabe en un rincón de casa, más un día corto e intenso de pesa rusa.",
     [&["db_full"], &[], &["kb_full"], &[], &["db_upper"], &["kb_cond"], &[]]),
    ("train_home_mix", "training", "Calisthenics, dumbbells and kettlebell: 4 days", "Calistenia, mancuernas y pesa rusa: 4 días",
     "Roman chair for push and pull, weights for legs and the rest. The most complete plan without leaving home.",
     "Silla romana para empuje y tirón, pesas para pierna y lo demás. El plan más completo sin salir de casa.",
     [&["cali_push"], &["kb_full"], &[], &["cali_pull"], &["db_full"], &[], &["mobility"]]),
    ("train_hybrid", "training", "Gym and calisthenics, 4 days", "Gimnasio y calistenia, 4 días",
     "Two gym days with weights and one day at home on the Roman chair, plus an easy run. A good bridge when you are starting at the gym.",
     "Dos días de gimnasio con pesas y un día en casa en la silla romana, más una carrera suave. Buen puente si estás empezando en el gimnasio.",
     [&["upper"], &[], &["lower"], &[], &["roman_full"], &["run_easy"], &[]]),
    ("train_ppl_3", "training", "Push, pull, legs: 3 days", "Empuje, tirón y pierna: 3 días",
     "Each gym day has one job, so sessions are focused and short.",
     "Cada día de gimnasio tiene un solo trabajo, así las sesiones son cortas y centradas.",
     [&["push"], &[], &["pull"], &[], &["legs"], &[], &["mobility"]]),
    ("train_ppl_6", "training", "Push, pull, legs: 6 days", "Empuje, tirón y pierna: 6 días",
     "The same three sessions twice a week. Only for when training is already a habit.",
     "Las mismas tres sesiones dos veces por semana. Solo cuando entrenar ya es un hábito.",
     [&["push"], &["pull"], &["legs"], &["push"], &["pull"], &["legs"], &[]]),
    ("train_minimum", "training", "The minimum that works: 2 days", "Lo mínimo que funciona: 2 días",
     "Two full-body sessions and a long walk. The easiest plan to keep when life is messy.",
     "Dos sesiones de cuerpo completo y una caminata larga. El plan más fácil de mantener cuando hay poco orden.",
     [&[], &["full_a"], &[], &[], &["full_b"], &[], &["walk"]]),
    ("train_beginner", "training", "Full body, 3 days", "Cuerpo completo, 3 días",
     "The classic way to start in the gym: the whole body three times a week, with a rest day in between.",
     "La forma clásica de empezar en el gimnasio: todo el cuerpo tres veces por semana, con un día de descanso entre medias.",
     [&["full_a"], &[], &["full_b"], &[], &["full_a"], &["walk"], &[]]),
    ("train_home", "training", "At home, no equipment: 3 days", "En casa sin material: 3 días",
     "Short bodyweight circuits at home, plus mobility. No gym needed.",
     "Circuitos cortos con el peso del cuerpo en casa, más movilidad. Sin gimnasio.",
     [&["home"], &[], &["home", "mobility"], &[], &["home"], &["walk"], &["mobility"]]),
    ("train_fatloss", "training", "Fat loss: strength and cardio, 4 days", "Perder grasa: fuerza y cardio, 4 días",
     "Two strength days to keep muscle and two cardio days to burn more.",
     "Dos días de fuerza para conservar músculo y dos de cardio para gastar más.",
     [&["full_a"], &["run_easy"], &[], &["full_b"], &[], &["intervals"], &["walk"]]),
    ("train_upper_lower", "training", "Upper and lower, 4 days", "Superior e inferior, 4 días",
     "More work per muscle for building size and strength once three days feel easy.",
     "Más trabajo por músculo para ganar tamaño y fuerza cuando tres días se quedan cortos.",
     [&["upper"], &["lower"], &[], &["upper"], &["lower"], &[], &["mobility"]]),
    ("train_run", "training", "Running with strength, 5 days", "Correr con fuerza, 5 días",
     "Three runs (easy, intervals, long) and two strength sessions for general fitness.",
     "Tres carreras (suave, series, larga) y dos sesiones de fuerza para estar en forma.",
     [&["full_a"], &["run_easy"], &[], &["intervals"], &["full_b"], &["run_long"], &[]]),
];

pub fn lang(conn: &Connection) -> &'static str {
    match conn.query_row("SELECT value FROM settings WHERE key='lang'", [], |r| r.get::<_, String>(0)).as_deref() {
        Ok("es") => "es",
        _ => "en",
    }
}

pub fn set_lang(conn: &Connection, lang: &str) -> Result<(), String> {
    if lang != "en" && lang != "es" {
        return Err("lang must be en or es".into());
    }
    conn.execute("INSERT OR REPLACE INTO settings(key,value) VALUES('lang',?)", [lang]).map(|_| ()).map_err(|e| e.to_string())
}

fn pick<'a>(es: bool, en: &'a str, sp: &'a str) -> &'a str {
    if es { sp } else { en }
}

/// The library row for a catalogue item, created in the app's language if it is not there yet
/// (under either language's name).
fn ensure(conn: &Connection, table: &str, key: &str, es: bool) -> rusqlite::Result<Option<i64>> {
    let t = db::now();
    let found = |a: &str, b: &str| conn.query_row(&format!("SELECT id FROM {table} WHERE name IN (?,?) ORDER BY id LIMIT 1"), [a, b], |r| r.get::<_, i64>(0)).ok();
    if table == "foods" {
        let Some(f) = FOODS.iter().find(|f| f.0 == key) else { return Ok(None) };
        if let Some(id) = found(f.1, f.2) {
            return Ok(Some(id));
        }
        conn.execute(
            "INSERT INTO foods(name,slot,kcal,protein,carbs,fat,notes,created_at) VALUES(?,?,?,?,?,?,?,?)",
            params![pick(es, f.1, f.2), f.3, f.4, f.5, f.6, f.7, pick(es, f.8, f.9), t],
        )?;
    } else {
        let Some(w) = WORKOUTS.iter().find(|w| w.0 == key) else { return Ok(None) };
        if let Some(id) = found(w.1, w.2) {
            return Ok(Some(id));
        }
        conn.execute(
            "INSERT INTO workouts(name,type,duration,intensity,exercises,created_at) VALUES(?,?,?,?,?,?)",
            params![pick(es, w.1, w.2), w.3, w.4, w.5, pick(es, w.6, w.7), t],
        )?;
    }
    Ok(Some(conn.last_insert_rowid()))
}

/// Adds every catalogue meal or workout that is not in the library yet. Returns how many.
/// Brings the built-in meals already in the library (found by name) back to the catalogue's
/// amounts, calories and macros. Returns how many changed.
pub fn refresh_foods(conn: &Connection) -> rusqlite::Result<usize> {
    let es = lang(conn) == "es";
    let mut n = 0;
    for f in FOODS.iter() {
        n += conn.execute(
            "UPDATE foods SET kcal=?1, protein=?2, carbs=?3, fat=?4, notes=?5 WHERE name IN (?6, ?7) AND (kcal IS NOT ?1 OR notes IS NOT ?5)",
            params![f.4, f.5, f.6, f.7, pick(es, f.8, f.9), f.1, f.2],
        )?;
    }
    Ok(n)
}

pub fn add_starters(conn: &Connection, table: &str) -> rusqlite::Result<usize> {
    let es = lang(conn) == "es";
    let before: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
    let keys: Vec<&str> = if table == "foods" { FOODS.iter().map(|f| f.0).collect() } else { WORKOUTS.iter().map(|w| w.0).collect() };
    for k in keys {
        ensure(conn, table, k, es)?;
    }
    let after: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
    Ok((after - before) as usize)
}

const PROFILE: [&str; 12] = ["sex", "age", "height", "weight", "activity", "goal", "train_days", "place", "equipment", "diet", "avoid", "notes"];

pub fn profile(conn: &Connection) -> Value {
    let raw: Option<String> = conn.query_row("SELECT value FROM settings WHERE key='profile'", [], |r| r.get(0)).ok();
    let saved: Value = raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let mut m = Map::new();
    for k in PROFILE {
        m.insert(k.into(), saved.get(k).cloned().unwrap_or(Value::Null));
    }
    Value::Object(m)
}

pub fn set_profile(conn: &Connection, body: &Map<String, Value>) -> Result<Value, String> {
    let mut cur = profile(conn);
    for (k, v) in body {
        let empty = v.is_null() || v.as_str() == Some("");
        let num = |min: f64, max: f64| -> Result<Value, String> {
            let n = v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse().ok()));
            match n {
                Some(n) if n >= min && n <= max => Ok(json!(n)),
                _ => Err(format!("{k} must be between {min} and {max}")),
            }
        };
        let choice = |set: &[&str]| -> Result<Value, String> {
            match v.as_str() {
                Some(s) if set.contains(&s) => Ok(json!(s)),
                _ => Err(format!("{k} must be one of: {}", set.join(", "))),
            }
        };
        let clean = match k.as_str() {
            _ if !PROFILE.contains(&k.as_str()) => return Err(format!("unknown field: {k}")),
            _ if empty => Value::Null,
            "sex" => choice(&["m", "f"])?,
            "goal" => choice(&["lose", "maintain", "gain"])?,
            "place" => choice(&["gym", "home"])?,
            "diet" => choice(&["any", "vegetarian", "pescatarian"])?,
            "age" => num(10.0, 120.0)?,
            "height" => num(100.0, 250.0)?,
            "weight" => num(20.0, 400.0)?,
            "activity" => num(1.2, 1.9)?,
            "train_days" => num(1.0, 7.0)?,
            _ => {
                let s = v.as_str().ok_or(format!("{k} must be text"))?.trim();
                if s.chars().count() > 1000 {
                    return Err(format!("{k} is too long (max 1000)"));
                }
                json!(s)
            }
        };
        cur[k.as_str()] = clean;
    }
    conn.execute("INSERT OR REPLACE INTO settings(key,value) VALUES('profile',?)", [cur.to_string()]).map_err(|e| e.to_string())?;
    Ok(cur)
}

fn day_kcal(keys: &[&str]) -> (i64, i64) {
    keys.iter().filter_map(|k| FOODS.iter().find(|f| f.0 == *k)).fold((0, 0), |a, f| (a.0 + f.4, a.1 + f.5))
}

fn averages(p: &Plan) -> (i64, i64) {
    let (k, pr) = p.6.iter().map(|d| day_kcal(d)).fold((0, 0), |a, d| (a.0 + d.0, a.1 + d.1));
    ((k as f64 / 7.0 / 50.0).round() as i64 * 50, (pr as f64 / 7.0 / 5.0).round() as i64 * 5)
}

/// Which ready-made plans fit the profile and the calorie target: (meal key, training key).
fn recommended(conn: &Connection) -> (Option<&'static str>, Option<&'static str>) {
    let p = profile(conn);
    let goal = p["goal"].as_str();
    let target = db::targets(conn)["kcal"].as_i64();
    let days = p["train_days"].as_f64().map(|d| d as i64);
    // Portions are fitted to the calorie target afterwards, so the choice is about the kind of food.
    let meal = match (p["diet"].as_str(), goal) {
        (Some("vegetarian"), _) => Some("meal_veggie"),
        (Some("pescatarian"), _) => Some("meal_pesc"),
        (_, Some("lose")) => Some("meal_cut"),
        (_, Some("gain")) => Some("meal_muscle"),
        (_, Some(_)) if days.is_some_and(|d| d >= 3) => Some("meal_active"),
        (_, Some(_)) => Some("meal_balanced"),
        _ => target.and_then(|t| PLANS.iter().filter(|x| x.1 == "meal" && !["meal_veggie", "meal_pesc"].contains(&x.0)).min_by_key(|x| (averages(x).0 - t).abs()).map(|x| x.0)),
    };
    // At home, a Roman chair, dip bars or a pull-up bar is enough for the calisthenics plans.
    let gear = p["equipment"].as_str().unwrap_or("").to_lowercase();
    let bars = ["roman", "silla", "paralel", "barra", "dip", "pull", "tower", "torre", "anillas", "rings"].iter().any(|w| gear.contains(w));
    let training = if p["place"] == "home" {
        let weights = ["mancuerna", "dumbbell", "pesa", "kettle", "rusa"].iter().any(|w| gear.contains(w));
        Some(match (bars, weights, days) {
            (true, true, _) => "train_home_mix",
            (true, false, Some(4..)) => "train_cali_4",
            (true, false, _) => "train_cali_3",
            (false, true, _) => "train_home_weights",
            _ => "train_home",
        })
    } else {
        days.map(|d| match (d, goal) {
            (..=2, _) => "train_minimum",
            (3, _) if bars => "train_hybrid",
            (6.., Some("gain")) => "train_ppl_6",
            (3, _) => "train_beginner",
            (4, Some("lose")) => "train_fatloss",
            (4, _) => "train_upper_lower",
            (_, Some("gain")) => "train_upper_lower",
            _ => "train_run",
        })
    };
    (meal, training)
}

/// The ready-made plans, in the app's language, each day spelled out.
pub fn list(conn: &Connection) -> Value {
    let es = lang(conn) == "es";
    let (meal, training) = recommended(conn);
    let target = db::targets(conn)["kcal"].as_i64();
    let plans: Vec<Value> = PLANS
        .iter()
        .map(|p| {
            let food = p.1 == "meal";
            let days: Vec<Value> = p.6.iter().map(|d| {
                    json!(d.iter().filter_map(|k| {
                        if food {
                            FOODS.iter().find(|f| f.0 == *k).map(|f| json!({ "name": pick(es, f.1, f.2), "slot": f.3, "kcal": f.4, "protein": f.5 }))
                        } else {
                            WORKOUTS.iter().find(|w| w.0 == *k).map(|w| json!({ "name": pick(es, w.1, w.2), "duration": w.4, "intensity": w.5 }))
                        }
                    }).collect::<Vec<_>>())
                }).collect();
            let mut v = json!({
                "key": p.0, "kind": p.1, "name": pick(es, p.2, p.3), "about": pick(es, p.4, p.5), "days": days,
                "recommended": Some(p.0) == meal || Some(p.0) == training,
            });
            if food {
                let (kcal, protein) = averages(p);
                v["kcal"] = json!(kcal);
                v["fit"] = json!(target);
                v["protein"] = json!(protein);
            } else {
                v["sessions"] = json!(p.6.iter().filter(|d| !d.is_empty()).count());
            }
            v
        })
        .collect();
    json!(plans)
}

/// The portion that brings a day of `kcal` to the target: steps of 0.05, between 0.6 and 1.6.
fn portion(kcal: f64, target: f64) -> f64 {
    if kcal <= 0.0 {
        return 1.0;
    }
    ((target / kcal * 20.0).round() / 20.0).clamp(0.6, 1.6)
}

/// Sets the portions of a meal plan so every day adds up to about `kcal` (the saved target when
/// none is given). Returns what the days average afterwards.
pub fn fit(conn: &Connection, plan: i64, kcal: Option<i64>) -> Result<i64, String> {
    let target = kcal.or_else(|| db::targets(conn)["kcal"].as_i64()).ok_or("set a daily calorie target first, or say how many kcal")?;
    if !(800..=6000).contains(&target) {
        return Err("kcal must be between 800 and 6000".into());
    }
    let run = || -> rusqlite::Result<i64> {
        let days = db::rows(conn, "SELECT i.weekday, SUM(f.kcal) AS kcal FROM plan_items i JOIN foods f ON f.id=i.food_id WHERE i.plan_id=? GROUP BY i.weekday", [plan])?;
        let mut total = 0.0;
        for d in &days {
            let base = d["kcal"].as_f64().unwrap_or(0.0);
            let f = portion(base, target as f64);
            total += base * f;
            conn.execute("UPDATE plan_items SET servings=? WHERE plan_id=? AND weekday=?", params![f, plan, d["weekday"].as_i64()])?;
        }
        Ok(if days.is_empty() { 0 } else { (total / days.len() as f64 / 10.0).round() as i64 * 10 })
    };
    run().map_err(|e| e.to_string())
}

/// Copies a ready-made plan into the user's plans, adding the meals or workouts it needs. A meal
/// plan gets its portions fitted to the calorie target when there is one.
pub fn apply(conn: &Connection, key: &str) -> Result<i64, String> {
    let p = PLANS.iter().find(|p| p.0 == key).ok_or(format!("there is no ready-made plan called {key}"))?;
    let es = lang(conn) == "es";
    let food = p.1 == "meal";
    let target = db::targets(conn)["kcal"].as_i64();
    let run = || -> rusqlite::Result<i64> {
        let name = pick(es, p.2, p.3).to_string();
        conn.execute("INSERT INTO plans(kind,name,created_at) VALUES(?,?,?)", params![p.1, name, db::now()])?;
        let plan = conn.last_insert_rowid();
        for (d, keys) in p.6.iter().enumerate() {
            for k in keys.iter() {
                if food {
                    let slot = FOODS.iter().find(|f| f.0 == *k).map(|f| f.3);
                    let id = ensure(conn, "foods", k, es)?;
                    conn.execute("INSERT INTO plan_items(plan_id,weekday,slot,food_id) VALUES(?,?,?,?)", params![plan, d as i64 + 1, slot, id])?;
                } else {
                    let id = ensure(conn, "workouts", k, es)?;
                    conn.execute("INSERT INTO plan_items(plan_id,weekday,workout_id) VALUES(?,?,?)", params![plan, d as i64 + 1, id])?;
                }
            }
        }
        Ok(plan)
    };
    let plan = run().map_err(|e| e.to_string())?;
    if food && target.is_some() {
        fit(conn, plan, target)?;
    }
    Ok(plan)
}
