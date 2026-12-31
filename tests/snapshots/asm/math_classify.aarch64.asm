
math_classify.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x0                // =0
               	fmov	d16, x0
               	fmov	d17, x0
               	fdiv	d0, d16, d17
               	fmov	x1, d0
               	and	x1, x1, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.hi	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.hs	<addr>
               	mov	x0, #0xb                // =11
               	ret
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.ls	<addr>
               	ret
               	mov	x0, #0xc                // =12
               	ret
