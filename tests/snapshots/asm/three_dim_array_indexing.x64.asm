
three_dim_array_indexing.x64:	file format elf64-x86-64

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
               	movzbq	<rip>, %rax # <addr>
               	movzbq	<rip>, %rcx # <addr>
               	addl	%eax, %ecx
               	movzbq	<rip>, %rdx # <addr>
               	addl	%edx, %ecx
               	movzbq	<rip>, %rdx # <addr>
               	addl	%edx, %ecx
               	cmpl	$0xa, %ecx
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movzbq	<rip>, %rcx # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	addl	%edx, %ecx
               	movzbq	<rip>, %rdx # <addr>
               	addl	%ecx, %edx
               	movzbq	<rip>, %rcx # <addr>
               	addl	%ecx, %edx
               	cmpl	$0x2a, %edx
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	movzbq	<rip>, %rdx # <addr>
               	movzbq	<rip>, %rsi # <addr>
               	addl	%esi, %edx
               	movzbq	<rip>, %rsi # <addr>
               	addl	%esi, %edx
               	movzbq	<rip>, %rsi # <addr>
               	addl	%esi, %edx
               	cmpl	$0x4a, %edx
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	cmpl	$0xc, %ecx
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	cmpb	$0x18, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	movzbq	<rip>, %rcx # <addr>
               	subl	%eax, %ecx
               	cmpl	$0xc, %ecx
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	movzbq	<rip>, %rcx # <addr>
               	subl	%eax, %ecx
               	cmpl	$0x4, %ecx
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
