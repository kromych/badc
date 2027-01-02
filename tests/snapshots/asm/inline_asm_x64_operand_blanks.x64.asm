
inline_asm_x64_operand_blanks.x64:	file format elf64-x86-64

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

<masked>:
               	vmovups	%zmm1, %zmm2 {%k1} {z}
               	retq

<main>:
               	subq	$0x28, %rsp
               	movl	$0x1, %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$0x1ad, %rax            # imm = 0x1AD
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x1, %edi
               	leaq	0x1a8(%rdi), %r8
               	addq	$0x3, %r8
               	movq	%r8, %rax
               	cmpq	$0x1ac, %rax            # imm = 0x1AC
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movsd	%xmm0, 0x10(%rsp)
               	movsd	%xmm1, 0x18(%rsp)
               	leaq	0x8(%rsp), %rax
               	leaq	0x18(%rsp), %rcx
               	leaq	0x10(%rsp), %rdx
               	fldl	(%rcx)
               	fldl	(%rdx)
               	fxch	%st(1)
               	fstpl	(%rax)
               	fstp	%st(0)
               	movsd	0x8(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x28, %rsp
               	retq
               	addb	%al, (%rax)
               	addb	%cl, -0x7c(%rbp,%rcx,4)

<blanks_at_file_scope>:
               	leaq	0x1a8(%rdi,%rsi,2), %r8
               	movq	%r8, %rax
               	retq
