
static_init_cast_funcptr.x64:	file format elf64-x86-64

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

<real_double>:
               	shll	%edi
               	movq	%rdi, %rax
               	retq

<real_negate>:
               	movl	%edi, %eax
               	negl	%eax
               	retq

<main>:
               	pushq	%rax
               	movl	$0x15, %edi
               	callq	*<rip> # <addr>
               	cmpl	$0x2a, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x7, %edi
               	callq	*<rip> # <addr>
               	cmpl	$-0x7, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi
               	callq	*<rip> # <addr>
               	cmpl	$0x64, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi
               	callq	*<rip> # <addr>
               	cmpl	$-0x11, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x64, (%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x6e, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
