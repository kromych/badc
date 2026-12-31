
return_value_in_callee_saved.aarch64:	file format elf64-littleaarch64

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

<hop_return_n>:
               	cmp	w0, #0x2
               	b.ge	<addr>
               	ret
               	ret

<hop>:
               	add	x0, x0, #0x1
               	ret

<main>:
               	mov	x0, #0x7                // =7
               	ret
