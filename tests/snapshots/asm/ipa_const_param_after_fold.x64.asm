
ipa_const_param_after_fold.x64:	file format elf64-x86-64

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

<fill>:
               	movl	<rip>, %eax # <addr>
               	addq	%rdi, %rax
               	movl	%eax, %eax
               	retq

<fill_first>:
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%esi, %esi
               	jmp	<addr>
               	movq	$-0x16, %rax
               	retq

<main>:
               	pushq	%rax
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	%eax, (%rcx,%rax,4)
               	leaq	0x1(%rax), %rdx
               	movl	%edx, 0x4(%rcx,%rax,4)
               	leaq	0x2(%rax), %rdx
               	movl	%edx, 0x8(%rcx,%rax,4)
               	leaq	0x3(%rax), %rdx
               	movl	%edx, 0xc(%rcx,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movl	$0x5, %edi
               	xorl	%esi, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
