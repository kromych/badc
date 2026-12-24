
math_h_declares_eval_types_and_xsi_constants.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	pushq	%rax
               	movsd	<rip>, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	comisd	<rip>, %xmm0
               	ja	<addr>
               	xorps	%xmm0, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	comisd	<rip>, %xmm0
               	ja	<addr>
               	xorps	%xmm0, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	comisd	<rip>, %xmm0
               	ja	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	sqrtsd	%xmm1, %xmm1
               	movsd	<rip>, %xmm2
               	vfmsub213sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) - xmm2
               	vandpd	<rip>, %xmm0, %xmm0
               	comisd	<rip>, %xmm0
               	ja	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	vsubsd	<rip>, %xmm0, %xmm0
               	vandpd	<rip>, %xmm0, %xmm0
               	comisd	<rip>, %xmm0
               	jbe	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
