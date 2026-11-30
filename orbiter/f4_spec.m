M_PER_FT = 0.3048;
KG_PER_LB = 0.45359237;
KG_PER_SLUG = 14.593902937;
N_PER_LBF = KG_PER_SLUG*M_PER_FT;

w_lb = 39000;
w_kg = w_lb*KG_PER_LB;

f_lbf = 36000;
f_n = f_lbf*N_PER_LBF;

J_slug_ft2 = [ 25000 0      2200  ;
	           0 122200    0  ;
		2200      0 139800 ];
J_kg_m2 = J_slug_ft2*KG_PER_SLUG*M_PER_FT*M_PER_FT;



fprintf('\nWeight = %1.0f lb or %1.0f kg', w_lb, w_kg);
fprintf('\nThrust = %1.0f lbf or %1.0f N', f_lbf, f_n);

fprintf('\nJ (slug-ft^2)\n');
disp(J_slug_ft2);
fprintf('J (Kg-m^2)\n');
disp(round(J_kg_m2));


fprintf('\n');


