
pointer_to_array_cast.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	movl	$0x30, %ecx
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vpinsrw	$0x1, %esi, %xmm0, %xmm0
               	movl	$0x2, %esi
               	vpinsrw	$0x2, %esi, %xmm0, %xmm0
               	movl	$0x3, %esi
               	vpinsrw	$0x3, %esi, %xmm0, %xmm0
               	movl	$0x4, %esi
               	vpinsrw	$0x4, %esi, %xmm0, %xmm0
               	movl	$0x5, %esi
               	vpinsrw	$0x5, %esi, %xmm0, %xmm0
               	movl	$0x6, %esi
               	vpinsrw	$0x6, %esi, %xmm0, %xmm0
               	movl	$0x7, %esi
               	vpinsrw	$0x7, %esi, %xmm0, %xmm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastw	%xmm1, %xmm1
               	movl	$0x3, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastw	%xmm2, %xmm2
               	vpmullw	%xmm2, %xmm0, %xmm3
               	leaq	(%rdx,%rax), %rsi
               	movups	%xmm3, (%rsi)
               	vpaddw	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	(%rsp), %rax
               	leaq	0x10(%rax), %rcx
               	subq	%rax, %rcx
               	cmpq	$0x10, %rcx
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x38, %rsp
               	retq
               	movswq	0x14(%rsp), %rax
               	cmpl	$0x1e, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	movswq	0xc(%rsp), %rax
               	cmpl	$0x12, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
