
libc_fp_classify.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
