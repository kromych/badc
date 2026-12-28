
self_declared_inline_library_functions_link.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #-0x3               // =-3
               	bl	<addr>
               	cmp	x0, #0x3
               	b.ne	<addr>
               	mov	x0, #-0x4               // =-4
               	bl	<addr>
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #2.00000000
               	fmov	d1, #-1.00000000
               	bl	<addr>
               	fmov	d1, #-2.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	fmov	d0, #5.00000000
               	fmov	d1, #3.00000000
               	bl	<addr>
               	fmov	d1, #2.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.50000000
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	fmov	d1, #12.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #2.00000000
               	fmov	d1, #3.00000000
               	fmov	d2, #1.00000000
               	bl	<addr>
               	fmov	d1, #7.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	fmov	s0, #2.00000000
               	fmov	s1, #3.00000000
               	fmov	s2, #1.00000000
               	bl	<addr>
               	fmov	s1, #7.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #-2.50000000
               	bl	<addr>
               	fmov	s1, #2.50000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
