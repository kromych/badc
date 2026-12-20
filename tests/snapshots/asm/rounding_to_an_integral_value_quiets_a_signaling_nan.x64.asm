
rounding_to_an_integral_value_quiets_a_signaling_nan.x64:	file format elf64-x86-64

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

<u2f>:
               	subq	$0x18, %rsp
               	movl	$0x7f800567, 0x8(%rsp)  # imm = 0x7F800567
               	movss	0x8(%rsp), %xmm0
               	addq	$0x18, %rsp
               	retq

<f2u>:
               	subq	$0x18, %rsp
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x10(%rsp)
               	movl	$0x7f800567, %edi       # imm = 0x7F800567
               	callq	<addr>
               	movss	%xmm0, 0x18(%rsp)
               	movabsq	$-0x7fffffffffa99, %rax # imm = 0xFFF8000000000567
               	movsd	0x10(%rsp), %xmm0
               	roundsd	$0x9, %xmm0, %xmm0
               	movq	%xmm0, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movss	0x18(%rsp), %xmm0
               	roundss	$0x9, %xmm0, %xmm0
               	callq	<addr>
               	movl	$0x7fc00567, %ecx       # imm = 0x7FC00567
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x1, %ebx
               	movsd	0x10(%rsp), %xmm0
               	roundsd	$0xa, %xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$-0x7fffffffffa99, %rcx # imm = 0xFFF8000000000567
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movss	0x18(%rsp), %xmm0
               	roundss	$0xa, %xmm0, %xmm0
               	callq	<addr>
               	movl	$0x7fc00567, %ecx       # imm = 0x7FC00567
               	cmpl	%ecx, %eax
               	je	<addr>
               	orl	$0x2, %ebx
               	movsd	0x10(%rsp), %xmm0
               	roundsd	$0xb, %xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$-0x7fffffffffa99, %rcx # imm = 0xFFF8000000000567
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movss	0x18(%rsp), %xmm0
               	roundss	$0xb, %xmm0, %xmm0
               	callq	<addr>
               	movl	$0x7fc00567, %ecx       # imm = 0x7FC00567
               	cmpl	%ecx, %eax
               	je	<addr>
               	orl	$0x4, %ebx
               	movq	%rbx, %rax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%ebx, %ebx
               	jmp	<addr>
