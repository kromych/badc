
struct_arg_indirect_subscript.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	fmov	d1, #4.00000000
               	ldr	d2, [x0, #0x8]
               	fmov	d3, #2.00000000
               	fmul	d4, d2, d3
               	fmadd	d5, d0, d1, d4
               	fmov	d4, #1.00000000
               	fadd	d6, d5, d4
               	fmov	d5, #11.50000000
               	fcmp	d6, d5
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	fmul	d2, d2, d3
               	fmadd	d0, d0, d1, d2
               	fadd	d0, d0, d4
               	fcmp	d0, d5
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	mov	x0, #0x0                // =0
               	ret
