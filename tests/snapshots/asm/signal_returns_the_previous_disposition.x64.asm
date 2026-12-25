
signal_returns_the_previous_disposition.x64:	file format elf64-x86-64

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
               	movl	$0xf, %edi
               	xorl	%esi, %esi
               	callq	<addr>
               	movl	$0xf, %edi
               	movl	$0x1, %esi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0xf, %edi
               	xorl	%esi, %esi
               	callq	<addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	movl	$0xf, %edi
               	movl	$0x1, %esi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	callq	<addr>
               	movl	$0x0, (%rax)
               	movq	$-0x1, %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x0, (%rax)
               	jg	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
