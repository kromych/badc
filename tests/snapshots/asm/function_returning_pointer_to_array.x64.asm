
function_returning_pointer_to_array.x64:	file format elf64-x86-64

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

<half>:
               	vdivsd	<rip>, %xmm0, %xmm0
               	retq

<twice>:
               	shll	%edi
               	movq	%rdi, %rax
               	retq

<mki>:
               	leaq	<rip>, %rax # <addr>
               	retq

<mkf>:
               	leaq	<rip>, %rax # <addr>
               	retq

<main>:
               	pushq	%rax
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	cmpl	$0x6, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movsd	<rip>, %xmm0
               	callq	*%rax
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x5, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %eax
               	popq	%r11
               	retq

<mkl>:
               	leaq	<rip>, %rax # <addr>
               	retq

<sig>:
               	testl	%edi, %edi
               	je	<addr>
               	leaq	-<rip>, %rax # <addr>
               	retq
               	xorl	%eax, %eax
               	jmp	<addr>
