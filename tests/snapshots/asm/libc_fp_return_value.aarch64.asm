
libc_fp_return_value.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	fmov	d0, #7.00000000
               	fmov	d1, #4.00000000
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	mov	x17, #0x1               // =1
               	csel	x20, xzr, x17, ne
               	fmov	s0, #7.00000000
               	fmov	s1, #4.00000000
               	bl	<addr>
               	fmov	s1, #3.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	cbz	x20, <addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
